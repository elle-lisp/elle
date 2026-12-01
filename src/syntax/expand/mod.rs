// audited: 2026-12-01
//! Hygienic macro expansion: the macro table, the unit under expansion, and the
//! walk that rewrites a form until no macro heads it.
//!
//! docs/macros.md
//! docs/impl/syntax.md
//!
//! Every scope an expander mints names the unit it is expanding, so a compile
//! begins its unit before it expands, and a transformer's compile runs in a
//! unit of its own.

mod collections;
mod compiletime;
mod define;
mod include;
mod introspection;
mod macro_expand;
mod macrodef;
mod matching;
mod prelude;
mod quasiquote;
mod scope;
#[cfg(test)]
mod tests;

pub use macrodef::{MacroDef, MacroParams};

use super::{ScopeId, Span, Syntax, SyntaxArena, SyntaxKind, Unit, UnitTag};
use crate::primitives::def::PrimitiveMeta;
use crate::symbol::SymbolTable;
use crate::value::SymbolId;
use crate::vm::VM;
use std::collections::HashMap;
use std::rc::Rc;

/// Maximum macro expansion depth before erroring (prevents infinite expansion)
const MAX_MACRO_EXPANSION_DEPTH: usize = 200;

/// Hygienic macro expander
pub struct Expander {
    /// Where the tree being expanded is born — the working arena of the
    /// compilation unit under expansion. Set per unit; a bare expander starts
    /// on the template arena so a test that never sets one still allocates
    /// somewhere live.
    arena: SyntaxArena,
    /// Where macro templates are copied to when a macro is defined. This is
    /// the instance's process-root syntax arena: a `MacroDef` outlives the
    /// unit that defined it and every unit that expands it
    /// (docs/impl/syntax.md).
    templates: SyntaxArena,
    /// The macros, by the `SymbolId` of each name.
    macros: HashMap<SymbolId, MacroDef>,
    /// Compile-time values defined by `begin-for-syntax` blocks.
    /// Always starts empty — the manual `Clone` impl resets it so that
    /// compile-time defs never leak between pipeline calls via the cache.
    pub(crate) compile_time_env: HashMap<String, crate::value::Value>,
    /// Pre-prelude exports from core.lisp. Persists across clones so
    /// that macro bodies compiled via `eval_syntax` can reference
    /// core functions like `last` and `butlast`.
    pub(crate) core_env: HashMap<String, crate::value::Value>,
    /// Primitive (+ stdlib export) metadata used to compile macro-transformer
    /// bodies via `eval_syntax`. `Rc` so that the per-pipeline-call clone is a
    /// pointer bump rather than a deep copy of the maps. The owning instance's
    /// `CompileCtx` sets this to `primitives` at construction and to
    /// `primitives + stdlib exports` once `init_stdlib` runs, and adds each
    /// primitive a host registers. REPL and host bindings are deliberately NOT
    /// included (macro bodies never resolve them).
    /// Because it rides on the `Expander`, `eval_syntax` reaches it without a
    /// separate `CompileCtx` borrow — which would alias the macro VM mid-expand.
    eval_meta: Rc<PrimitiveMeta>,
    /// Whether a macro body compiled through `eval_syntax` grafts its calls, as
    /// the owning `CompileCtx`'s units do. It rides here for the reason
    /// `eval_meta` does.
    graft: crate::config::GraftPolicy,
    /// The unit under expansion, and what it has minted.
    unit: Unit,
    /// The chain of files being included, which the cycle check reads.
    includes: crate::pipeline::Includes,
    expansion_depth: usize,
    /// Whether the expander is compiling a transformer or a
    /// `begin-for-syntax` body: code that runs at expansion and builds code,
    /// so a quasiquote's template symbols keep their scopes. A clone starts
    /// outside both.
    in_transformer: bool,
    /// The `W006` findings of this expander's expansions. A clone starts
    /// empty, so a compile reads only its own.
    findings: Vec<crate::lint::Diagnostic>,
}

impl Clone for Expander {
    fn clone(&self) -> Self {
        Expander {
            arena: self.arena,
            templates: self.templates,
            macros: self.macros.clone(),
            compile_time_env: HashMap::new(), // always fresh — never inherit compile-time defs
            core_env: self.core_env.clone(),  // persists — needed by macro bodies
            eval_meta: Rc::clone(&self.eval_meta), // shared pointer; immutable after stdlib load
            graft: self.graft,
            unit: self.unit,
            includes: crate::pipeline::Includes::default(),
            expansion_depth: self.expansion_depth,
            in_transformer: false,
            findings: Vec::new(),
        }
    }
}

impl Expander {
    /// Build an expander over `heap`'s process-root syntax arena.
    ///
    /// # Safety
    /// `heap` must point at a live `FiberHeap` for the expander's whole life.
    pub unsafe fn new(heap: *mut crate::value::fiberheap::FiberHeap) -> Self {
        let templates = SyntaxArena::templates(heap);
        Expander {
            arena: templates,
            templates,
            macros: HashMap::new(),
            compile_time_env: HashMap::new(),
            core_env: HashMap::new(),
            eval_meta: Rc::new(PrimitiveMeta::default()),
            graft: crate::config::GraftPolicy::On,
            // An expander that no compile began a unit on, as a test's is,
            // still mints under a tag of its own.
            unit: Unit::begin(UnitTag::of("<expander>", &[])),
            includes: crate::pipeline::Includes::default(),
            expansion_depth: 0,
            in_transformer: false,
            findings: Vec::new(),
        }
    }

    /// Compile `body` as code that runs at expansion: a transformer's or a
    /// `begin-for-syntax` definition's. Its quasiquotes build code, and the
    /// expander's state before the call returns after it.
    pub(super) fn eval_at_expansion(
        &mut self,
        body: Syntax,
        symbols: &mut SymbolTable,
        vm: &mut VM,
    ) -> Result<crate::value::Value, String> {
        let outer = std::mem::replace(&mut self.in_transformer, true);
        let out = crate::pipeline::eval_syntax(body, self, symbols, vm);
        self.in_transformer = outer;
        out
    }

    /// Build an expander over `vm`'s heap — the safe form of [`new`](Self::new)
    /// for a caller that already holds the VM its transformers will run on.
    pub fn on_vm(vm: &mut VM) -> Self {
        // Safe: the heap the VM points at is leaked for the process (or owned
        // by the instance that built the VM), so it outlives the expander.
        unsafe { Expander::new(vm.heap_ptr) }
    }

    /// The arena the tree under expansion is born in.
    pub fn arena(&self) -> SyntaxArena {
        self.arena
    }

    /// Point this expander at the working arena of the unit it is about to
    /// expand: the arena's region dies with the unit, so every node the
    /// expansion builds dies with it too.
    ///
    /// The pipeline does not call this directly. `CompileCtx`'s
    /// `with_macro_expansion` and `expander_and_meta` take the arena and hand
    /// out an expander already pointed at it. So an expansion cannot end up
    /// allocating into the process-root template arena by omission. It is here
    /// for the two expanders the pipeline does not own: the VM's cached `eval`
    /// expander and the bare one that loads core.lisp.
    pub fn set_arena(&mut self, arena: SyntaxArena) {
        self.arena = arena;
    }

    /// The primitive(+stdlib) metadata for compiling macro-transformer bodies
    /// (`eval_syntax`). See the `eval_meta` field.
    pub fn eval_meta(&self) -> &PrimitiveMeta {
        &self.eval_meta
    }

    /// Replace the macro-body compile metadata. The owning `CompileCtx` calls
    /// this with `primitives` at construction and `primitives + stdlib exports`
    /// after `init_stdlib`, and `register_primitive` calls it with each
    /// primitive a host registers.
    pub fn set_eval_meta(&mut self, meta: PrimitiveMeta) {
        self.eval_meta = Rc::new(meta);
    }

    /// Whether a macro body this expander compiles grafts its calls.
    pub(crate) fn graft(&self) -> crate::config::GraftPolicy {
        self.graft
    }

    /// Set whether a macro body this expander compiles grafts its calls.
    pub(crate) fn set_graft(&mut self, graft: crate::config::GraftPolicy) {
        self.graft = graft;
    }

    /// Define the macro `name` over `params` and `template`. Both trees are
    /// copied into the template arena, because a macro outlives the unit that
    /// defined it and every unit that expands it (docs/impl/syntax.md).
    pub fn define_macro(&mut self, name: &str, params: MacroParams, template: Syntax) {
        let params = MacroParams::new(params.syntax().copy_into(&self.templates));
        let template = template.copy_into(&self.templates);
        self.insert_macro(MacroDef::new(name, params, template));
    }

    /// Enter `def` in the table under its name, as it stands: a boot image's
    /// macro, whose trees already live in the hydrated region.
    pub(crate) fn insert_macro(&mut self, def: MacroDef) {
        self.macros.insert(SymbolId::of(&def.name), def);
    }

    /// The macro `name` names, if any.
    pub(crate) fn lookup_macro(&self, name: &str) -> Option<&MacroDef> {
        self.macros.get(&SymbolId::of(name))
    }

    /// Check if any macros are registered (used to detect if prelude is loaded)
    pub fn has_macros(&self) -> bool {
        !self.macros.is_empty()
    }

    /// Return the macro definitions. The REPL reads them to keep the macros a
    /// line defined for later lines (`CompileCtx::register_repl_macros`).
    pub fn macros(&self) -> &HashMap<SymbolId, MacroDef> {
        &self.macros
    }

    /// Start expanding the unit `tag` names: every scope this expander mints
    /// from here names that unit, its counts start at zero, and the
    /// `begin-for-syntax` definitions and the include chain of the last unit
    /// are gone.
    ///
    /// The pipeline does not call this directly — `CompileCtx`'s
    /// `with_macro_expansion` and `expander_and_meta` take the unit and hand
    /// out an expander that has begun it, as they do the arena. It is here for
    /// the VM's cached `eval` expander and the bare one that loads core.lisp.
    pub(crate) fn begin_unit(&mut self, tag: UnitTag) {
        self.unit = Unit::begin(tag);
        self.compile_time_env.clear();
        self.includes = crate::pipeline::Includes::default();
    }

    /// Run `f` in the unit `tag` names, and resume this expander's unit after
    /// it, with the counts it had. A transformer's compile and the prelude run
    /// this way, inside whatever unit first needs them.
    pub(crate) fn in_unit<R>(&mut self, tag: UnitTag, f: impl FnOnce(&mut Self) -> R) -> R {
        let outer = std::mem::replace(&mut self.unit, Unit::begin(tag));
        let out = f(self);
        self.unit = outer;
        out
    }

    /// The unit under expansion, for the VM to borrow while code the
    /// expansion runs calls `gensym`.
    pub(crate) fn unit_mut(&mut self) -> &mut Unit {
        &mut self.unit
    }

    /// Merge macro definitions from another Expander. Existing macros
    /// with the same name are overwritten. A REPL line's expander takes the
    /// macros earlier lines defined this way.
    pub fn merge_macros(&mut self, other: &HashMap<SymbolId, MacroDef>) {
        for (&name, def) in other {
            self.macros.insert(name, def.clone());
        }
    }

    /// Hand over the `W006` findings this expander's expansions made, and
    /// keep none (docs/cookbook/lint-rules.md).
    pub(crate) fn take_findings(&mut self) -> Vec<crate::lint::Diagnostic> {
        std::mem::take(&mut self.findings)
    }

    /// Release the region reference each cached transformer holds, and leave
    /// every cell empty. A cell releases on its own when its last clone drops,
    /// but the instance's master expander drops after teardown has counted the
    /// residue. `CompileCtx::release` calls this first, so the count sees none.
    pub fn release_cached_transformers(&mut self) {
        for def in self.macros.values() {
            def.cell().release();
        }
    }

    /// Create a symbol syntax node
    fn make_symbol(&self, name: &str, span: Span) -> Syntax {
        Syntax::symbol(&self.arena, name, span)
    }

    /// Create a list syntax node
    fn make_list(&self, items: Vec<Syntax>, span: Span) -> Syntax {
        Syntax::list(&self.arena, &items, span)
    }

    /// Expand every macro in `syntax`, and push what it expands to onto `out`:
    /// one form, or for an include, each form of the file it names. The
    /// keywords of `syntax` are learned already, as `expand_learned`'s are.
    fn expand_into(
        &mut self,
        syntax: Syntax,
        out: &mut Vec<Syntax>,
        symbols: &mut SymbolTable,
        vm: &mut VM,
    ) -> Result<(), String> {
        // Point the transformer-running VM at the table THIS expansion uses, so a
        // transformer's `gensym`/`syntax/->datum`/`read` (via `ctx.vm().symbols()`)
        // interns into the same table the expander threads. Idempotent across
        // recursion; the table is reborrowed per transformer call, never touched
        // simultaneously (docs/impl/region/ctx.md).
        vm.set_symbols(symbols as *mut SymbolTable);
        let expanded = match &syntax.kind {
            SyntaxKind::Symbol(_) => Ok(syntax),
            SyntaxKind::List(items) if !items.is_empty() => match items[0].as_symbol() {
                // A definition registers and expands to nil.
                Some("defmacro" | "define-macro") => self.handle_defmacro(items, &syntax.span),
                Some("macro?") => self.handle_macro_predicate(items, &syntax.span),
                Some("expand-macro") => self.handle_expand_macro(items, &syntax.span, symbols, vm),
                Some("begin-for-syntax") => {
                    self.handle_begin_for_syntax(items, &syntax.span, symbols, vm)
                }
                Some("match") => self.expand_match(items, &syntax, symbols, vm),
                Some("let" | "letrec" | "def" | "var" | "fn") => {
                    self.expand_binder(items, &syntax, symbols, vm)
                }
                Some(name) => {
                    if let Some(include) = crate::pipeline::IncludeName::of(&syntax) {
                        return self.splice_include(syntax, include, out, symbols, vm);
                    }
                    if let Some(macro_def) = self.lookup_macro(name).cloned() {
                        let args = &items[1..];
                        return self.expand_macro_call(&macro_def, args, &syntax, out, symbols, vm);
                    }
                    self.expand_seq(&syntax, symbols, vm)
                }
                None => self.expand_seq(&syntax, symbols, vm),
            },
            SyntaxKind::Array(_)
            | SyntaxKind::ArrayMut(_)
            | SyntaxKind::Struct(_)
            | SyntaxKind::StructMut(_)
            | SyntaxKind::Set(_)
            | SyntaxKind::SetMut(_) => self.expand_seq(&syntax, symbols, vm),
            SyntaxKind::Quote(_) => {
                // Don't expand inside quote
                Ok(syntax)
            }
            SyntaxKind::Quasiquote(inner) => {
                // Convert quasiquote to code that builds the structure
                self.quasiquote_to_code(inner, 1, &syntax.span, symbols, vm)
            }
            SyntaxKind::Splice(inner) => {
                let expanded = self.expand_learned(**inner, symbols, vm)?;
                Ok(Syntax::with_scope_slice(
                    SyntaxKind::Splice(self.arena.node(expanded)),
                    syntax.span,
                    syntax.scope_slice(),
                ))
            }
            SyntaxKind::StringMut(s) => {
                // @"..." desugars to (%thaw "...") at expansion time. A string
                // literal discharges `%thaw`'s immutable operand, and inference
                // types the fresh copy it answers as a mutable string.
                let thaw_sym =
                    Syntax::symbol_scoped(&self.arena, "%thaw", syntax.span, &[ScopeId::PRIMITIVE]);
                let str_lit = Syntax::with_scope_slice(
                    SyntaxKind::String(*s),
                    syntax.span,
                    syntax.scope_slice(),
                );
                Ok(Syntax::with_scope_slice(
                    SyntaxKind::List(self.arena.nodes(&[thaw_sym, str_lit])),
                    syntax.span,
                    syntax.scope_slice(),
                ))
            }
            _ => Ok(syntax),
        };
        out.push(expanded?);
        Ok(())
    }
}
