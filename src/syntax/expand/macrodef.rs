// audited: 2026-12-01
//! A counted handle on a macro value: its name, its parameter list, its template, and its transformer slot.
//!
//! src/syntax/expand/overview.md
//! docs/macros/values.md

use super::{Span, Syntax, SyntaxArena};
use crate::hir::region::RuntimeRegion;
use crate::value::fiberheap::FiberHeap;
use crate::value::macroval::Macro;
use crate::value::{SymbolId, Value};

/// A macro's parameter list as written: the list or array node the
/// transformer's `fn` takes as its own, so a parameter may be a pattern.
///
/// A newtype, because a definition holds two trees, and the template must not
/// go where the parameter list does.
#[derive(Debug, Clone, Copy)]
pub struct MacroParams(Syntax);

impl MacroParams {
    /// The parameter list `list`, a list or array node.
    pub fn new(list: Syntax) -> Self {
        MacroParams(list)
    }

    /// A list of the plain names `names`, born in `arena`, for a definition
    /// built by hand.
    pub fn symbols(arena: &SyntaxArena, names: &[&str], span: Span) -> Self {
        let items: Vec<Syntax> = names
            .iter()
            .map(|name| Syntax::symbol(arena, name, span))
            .collect();
        MacroParams(Syntax::list(arena, &items, span))
    }

    /// The parameter list as written.
    pub fn syntax(&self) -> Syntax {
        self.0
    }
}

impl std::fmt::Display for MacroParams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// A handle on a macro value, which holds one reference to the macro's region.
///
/// A clone takes a reference and a drop gives one back, as a `CodeUnit` does
/// for a code region. Each reference is noted as a Rust hold, because no edge
/// table can see a holder in Rust (docs/impl/region/macroscope.md).
pub struct MacroDef {
    /// The name the macro's symbol spells, for a message or a sort.
    pub name: String,
    value: Value,
    heap: *mut FiberHeap,
}

impl MacroDef {
    /// Build the macro `name` over `params` and `template` in a region of its
    /// own on `heap`, and take the region's first reference.
    ///
    /// # Safety
    /// `heap` must outlive the handle and every clone of it.
    pub(crate) unsafe fn define(
        heap: *mut FiberHeap,
        name: &str,
        params: MacroParams,
        template: Syntax,
    ) -> Self {
        let on = &mut *heap;
        let region = on.new_runtime_region();
        let symbol = Value::symbol(SymbolId::of(name));
        let value = crate::value::build::macro_value(on, symbol, params.syntax(), template, region);
        on.note_rust_hold(region);
        MacroDef {
            name: name.to_string(),
            value,
            heap,
        }
    }

    /// Take a handle on the macro `value`, which lives on `heap` under `name`:
    /// a macro a boot image carries.
    ///
    /// # Safety
    /// `heap` must hold `value`, and outlive the handle and every clone of it.
    pub(crate) unsafe fn hold(heap: *mut FiberHeap, name: &str, value: Value) -> Self {
        let def = MacroDef {
            name: name.to_string(),
            value,
            heap,
        };
        def.take_reference();
        def
    }

    /// The heap value of type `:macro` this handle holds.
    pub fn value(&self) -> Value {
        self.value
    }

    /// The parameter list as written.
    pub fn params(&self) -> MacroParams {
        MacroParams::new(*self.fields().params().as_syntax().expect("a syntax object"))
    }

    /// The body.
    pub fn template(&self) -> Syntax {
        *self
            .fields()
            .template()
            .as_syntax()
            .expect("a syntax object")
    }

    /// The compiled transformer, once an expansion has compiled it.
    pub fn transformer(&self) -> Option<Value> {
        Some(self.fields().transformer()).filter(|v| !v.is_nil())
    }

    /// Fill the empty transformer slot with `closure`, and give back the
    /// reference the compile left on the closure's region: the slot's edge
    /// holds it from here (docs/macros/values.md).
    pub(crate) fn fill(&self, closure: Value) {
        // Safe: `define`'s and `hold`'s contracts keep the heap alive.
        let heap = unsafe { &mut *self.heap };
        crate::value::arena::fill_macro_slot(heap, self.value, closure);
        let region = crate::value::arena::region_of(heap, closure);
        crate::value::arena::decref_region(heap, region);
    }

    /// Empty the transformer slot, giving back the reference it holds. Teardown
    /// alone calls it (docs/macros/values.md).
    pub(crate) fn empty(&self) {
        // Safe: `define`'s and `hold`'s contracts keep the heap alive.
        crate::value::arena::empty_macro_slot(unsafe { &mut *self.heap }, self.value);
    }

    /// Whether `other` holds the same macro: a clone of this handle, not a
    /// macro defined again under the same name.
    pub(crate) fn same_definition(&self, other: &MacroDef) -> bool {
        self.value == other.value
    }

    fn fields(&self) -> &Macro {
        self.value.as_macro().expect("a macro handle holds a macro")
    }

    /// The region the macro lives in.
    fn region(&self) -> RuntimeRegion {
        // Safe: `define`'s and `hold`'s contracts keep the heap alive.
        crate::value::arena::region_of(unsafe { &*self.heap }, self.value)
            .expect("a macro lives in a region")
    }

    fn take_reference(&self) {
        let region = self.region();
        // Safe: `define`'s and `hold`'s contracts keep the heap alive.
        let heap = unsafe { &mut *self.heap };
        heap.incref_region(region);
        heap.note_rust_hold(region);
    }
}

impl Clone for MacroDef {
    fn clone(&self) -> Self {
        self.take_reference();
        MacroDef {
            name: self.name.clone(),
            value: self.value,
            heap: self.heap,
        }
    }
}

impl Drop for MacroDef {
    fn drop(&mut self) {
        let region = self.region();
        // Safe: `define`'s and `hold`'s contracts keep the heap alive.
        let heap = unsafe { &mut *self.heap };
        heap.drop_rust_hold(region);
        heap.decref_region(region);
    }
}

impl std::fmt::Debug for MacroDef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MacroDef")
            .field("name", &self.name)
            .field("transformer", &self.transformer())
            .finish()
    }
}
