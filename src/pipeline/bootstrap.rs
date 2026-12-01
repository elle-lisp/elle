// audited: 2026-12-01
//! The core.lisp bootstrap: compile and run the core module before any compile context exists, and the exports a boot leaves.
//!
//! src/pipeline/overview.md
//! docs/impl/image/boot.md
//!
//! core.lisp is the first Elle this process runs, so it compiles through a
//! bare expander with no prelude macros and an analyzer seeded with the
//! primitives alone. Its exports reach user code as globals and macro bodies
//! through the expander core env.

use crate::primitives::def::PrimitiveMeta;
use crate::signals::Signal;
use crate::symbol::SymbolTable;
use crate::syntax::Expander;
use crate::value::arena::RootRef;
use crate::vm::VM;

/// core.lisp source, embedded at compile time.
use super::sources::CORE;

/// The two export structs a boot leaves behind: core.lisp's and stdlib.lisp's.
///
/// Both are process roots already, so holding them costs nothing. The boot
/// dump reads them, because they are the root set an image carries. Each is
/// nil until the boot that produces it runs.
#[derive(Debug, Clone, Copy)]
pub struct BootExports {
    pub core: crate::value::Value,
    pub stdlib: crate::value::Value,
}

impl Default for BootExports {
    fn default() -> Self {
        BootExports {
            core: crate::value::Value::NIL,
            stdlib: crate::value::Value::NIL,
        }
    }
}

/// Install core.lisp's exports: by name into the expander's `core_env`, which
/// macro bodies resolve through, and by id into `meta`, which user code sees
/// as globals.
///
/// Both boots end here: a source boot with the struct core.lisp returned, an
/// image boot with the one its image carries. So neither can register an
/// export the other would not.
pub fn install_core_exports(
    exports_val: crate::value::Value,
    symbols: &mut SymbolTable,
    meta: &mut PrimitiveMeta,
    expander: &mut Expander,
) {
    let exports_struct = exports_val
        .as_struct()
        .expect("core.lisp must return a struct");
    for (key, value) in exports_struct.iter() {
        if let crate::value::types::TableKey::Keyword(hash) = key {
            // The export struct was read from module source, or its spellings
            // came in with an image's name table; a miss is a missed learning
            // site either way.
            let name = symbols
                .keyword_name(*hash)
                .map(str::to_string)
                .unwrap_or_else(|| panic!("module export key {:#x} has no learned spelling", hash));
            // core_env: name-keyed, used by eval_syntax for macro bodies
            expander.core_env.insert(name.clone(), *value);
            // meta: SymbolId-keyed, used by compile_file for user code
            let sym_id = symbols.intern(&name);
            let signal = if let Some(c) = value.as_closure() {
                c.template.signal()
            } else {
                Signal::silent()
            };
            meta.signals.insert(sym_id, signal);
            meta.functions.insert(sym_id, *value);
        }
    }
}

/// Compile and execute core.lisp, and install its exports with
/// [`install_core_exports`].
///
/// Runs the whole pipeline (read, expand, analyze, regularize, infer regions,
/// lower, emit, execute) without a `CompileCtx`, because this runs while one
/// is being built. The bare expander has no prelude macros, so core.lisp uses
/// only special forms and primitives.
///
/// Answers the export struct, which the boot dump writes into its image.
pub(super) fn compile_core(
    vm: &mut VM,
    symbols: &mut SymbolTable,
    meta: &mut PrimitiveMeta,
    expander: &mut Expander,
) -> crate::value::Value {
    use crate::hir::{Analyzer, BindingArena, FileForm};
    use crate::lir::{Emitter, Lowerer};
    use crate::reader::read_syntax_all;
    use crate::syntax::Span;
    use std::rc::Rc;

    // core.lisp is one compilation unit with its own working arena, freed
    // when this returns; its exports are `Value`s, which carry no syntax.
    let heap_ptr = vm.heap_ptr;
    let syntax_arena = crate::syntax::SyntaxArena::mint(unsafe { &mut *heap_ptr });
    let syntaxes =
        read_syntax_all(syntax_arena, CORE, "<core>").expect("core.lisp parsing must succeed");

    // Expand with bare expander (no prelude)
    let mut bare_expander = unsafe { Expander::new(heap_ptr) };
    bare_expander.set_arena(syntax_arena);
    bare_expander.begin_unit(crate::syntax::UnitTag::of("<core>", &syntaxes));
    let expanded_forms: Vec<_> = syntaxes
        .into_iter()
        .map(|s| bare_expander.expand(s, symbols, vm))
        .collect::<Result<_, _>>()
        .expect("core.lisp expansion must succeed");

    let forms: Vec<FileForm> = expanded_forms
        .iter()
        .map(crate::hir::classify_form)
        .collect();
    let span = if expanded_forms.is_empty() {
        Span::synthetic()
    } else {
        expanded_forms[0]
            .span
            .merge(&expanded_forms[expanded_forms.len() - 1].span)
    };

    let mut arena = BindingArena::new();
    let mut analyzer = Analyzer::new_with_primitives(
        symbols,
        &mut arena,
        meta.signals.clone(),
        meta.arities.clone(),
    );
    analyzer.bind_primitives(meta);
    let mut hir = analyzer
        .analyze_file(forms, span)
        .expect("core.lisp analysis must succeed");
    let prim_values = analyzer.primitive_values().clone();
    let errors = analyzer.take_errors();
    drop(analyzer);

    if !errors.is_empty() {
        for e in &errors {
            eprintln!("core.lisp analysis error: {:?}", e);
        }
        panic!("core.lisp analysis produced {} error(s)", errors.len());
    }

    let types = crate::hir::regularize(
        &mut hir,
        &mut arena,
        symbols,
        &prim_values,
        crate::config::GraftPolicy::On,
    )
    .expect("core.lisp's %-intrinsic calls must meet their operand contracts");

    let pc = crate::lir::intrinsics::PrimitiveClassification::new(meta);
    let region_info =
        crate::hir::analyze_regions_with(&hir, &arena, pc.call_classification.clone());
    if crate::config::get().trace_bits() & crate::config::trace_bits::REGIONS != 0 {
        eprintln!(
            "[trace:regions] cache (core.lisp):\n{}",
            crate::hir::format_regions(&region_info, &arena, Some(symbols))
        );
    }
    let mut lowerer = Lowerer::new(&arena)
        .with_heap(unsafe { &mut *heap_ptr })
        .with_symbols(symbols)
        .with_primitive_classification(pc)
        .with_primitive_values(prim_values)
        .with_region_info(region_info)
        .with_type_info(types);
    let lir_module = lowerer
        .lower(&hir)
        .expect("core.lisp lowering must succeed");
    // The lowerer borrows `symbols` until it drops, and the exports below
    // intern into them.
    drop(lowerer);

    let code = crate::value::CodeArena::mint(unsafe { &mut *heap_ptr });
    let mut emitter = Emitter::new(code);
    let bytecode = emitter.emit_module(&lir_module).bytecode;

    let closure_val = vm
        .execute(&crate::value::CodeUnit::new(code, bytecode))
        .expect("core.lisp execution must succeed");

    let closure = closure_val
        .as_closure()
        .expect("core.lisp must return a closure");
    let env = Rc::new(crate::primitives::module_init::build_closure_call_env(
        closure,
        &[],
    ));
    let exports_val = vm
        .execute_code(closure.template.code(), Some(&env))
        .expect("core.lisp export closure must succeed");

    // Root the export struct and the module closure that built it, not each
    // export. The struct holds every export, and the `Value`s that
    // `install_core_exports` copies into `core_env` and `meta` alias its
    // regions. Each root takes the one reference its `execute` call returned,
    // so the exports live for the process and the teardown sweep reclaims them
    // by cascade. The two are distinct regions, so neither is released twice.
    let heap = unsafe { &mut *vm.heap_ptr };
    crate::value::arena::register_process_root(heap, closure_val, RootRef::Take);
    crate::value::arena::register_process_root(heap, exports_val, RootRef::Take);

    install_core_exports(exports_val, symbols, meta, expander);

    // core.lisp's tree has done its work: nothing beyond this point reads it.
    // A macro core.lisp defined would live in a region of its own, which
    // frees when `bare_expander`, its one holder, drops.
    unsafe { (*heap_ptr).decref_region_if_present(syntax_arena.region()) };
    exports_val
}
