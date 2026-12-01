// audited: 2026-12-01
//! A macro definition: its name, its parameter list, its template, and the
//! cell that caches its compiled transformer.
//!
//! src/syntax/expand/overview.md
//! docs/macros/values.md

use super::{Span, Syntax, SyntaxArena};
use crate::value::fiberheap::FiberHeap;
use crate::value::Value;
use std::cell::Cell;
use std::rc::Rc;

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

/// A macro definition, stored as syntax.
#[derive(Debug, Clone)]
pub struct MacroDef {
    pub name: String,
    pub params: MacroParams,
    pub template: Syntax,
    transformer: TransformerCell,
}

impl MacroDef {
    /// A definition whose transformer is not compiled yet.
    pub fn new(name: impl Into<String>, params: MacroParams, template: Syntax) -> Self {
        MacroDef {
            name: name.into(),
            params,
            template,
            transformer: TransformerCell::default(),
        }
    }

    /// The compiled transformer, once an expansion has compiled it.
    pub fn transformer(&self) -> Option<Value> {
        self.transformer.get()
    }

    /// The heap value of type `:macro` that holds this definition: nil, because
    /// a definition is a Rust struct and no heap value holds it.
    pub fn value(&self) -> Value {
        Value::NIL
    }

    /// The cell that caches this definition's compiled transformer. Every
    /// clone of the definition shares it.
    pub(crate) fn cell(&self) -> &TransformerCell {
        &self.transformer
    }

    /// Whether `other` shares this definition's transformer cell: a clone of
    /// the same `defmacro`, not a definition made again under the same name.
    pub(crate) fn same_definition(&self, other: &MacroDef) -> bool {
        Rc::ptr_eq(&self.transformer.0, &other.transformer.0)
    }
}

/// The compiled `(fn (params...) template)` closure of one macro definition,
/// filled on first expansion.
///
/// The cell is filled lazily, because a template literal's scopes are the
/// ones its real expansion context gives it. It is shared by every clone of
/// its definition, so the first compile that expands the macro fills it once
/// and every later compile reuses it.
///
/// A filled cell owns one reference to the transformer's region, and the last
/// clone to drop gives it back on the heap the transformer was compiled on.
#[derive(Clone, Default)]
pub(crate) struct TransformerCell(Rc<Slot>);

impl TransformerCell {
    /// The compiled transformer, if an expansion has compiled it.
    pub(crate) fn get(&self) -> Option<Value> {
        self.0.filled.get().map(|f| f.value)
    }

    /// Store a compiled transformer, and take over one reference to its region.
    ///
    /// # Safety
    /// `value` must live on `heap`, and `heap` must outlive every clone of this
    /// cell that still holds it.
    pub(crate) unsafe fn fill(&self, heap: *mut FiberHeap, value: Value) {
        debug_assert!(self.get().is_none(), "a transformer cell is filled once");
        self.0.release();
        crate::value::arena::hold_transformer(&mut *heap, value);
        self.0.filled.set(Some(Filled { value, heap }));
    }

    /// Give back the region reference, and leave the cell empty for every
    /// clone that shares it.
    pub(crate) fn release(&self) {
        self.0.release();
    }
}

/// What a filled cell holds: the closure, and the heap whose region it is in.
#[derive(Clone, Copy)]
struct Filled {
    value: Value,
    heap: *mut FiberHeap,
}

/// The storage every clone of one cell shares.
#[derive(Default)]
struct Slot {
    filled: Cell<Option<Filled>>,
}

impl Slot {
    fn release(&self) {
        if let Some(Filled { value, heap }) = self.filled.take() {
            // Safe: `fill`'s contract keeps the heap alive while a clone of
            // the cell holds a transformer on it.
            crate::value::arena::release_transformer(unsafe { &mut *heap }, value);
        }
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.release();
    }
}

impl std::fmt::Debug for TransformerCell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("TransformerCell").field(&self.get()).finish()
    }
}
