// audited: 2026-12-01
//! A macro value's fields: its name, its parameter list, its template, and the transformer slot its first expansion fills.
//!
//! docs/macros/values.md

use std::cell::Cell;

use crate::value::Value;

/// The fields of `HeapObject::Macro`, five values with `traits`.
///
/// The slot is the one field written after the macro is built.
/// `arena::fill_macro_slot` fills it and `arena::empty_macro_slot` empties it,
/// each beside the edge it records or removes.
#[repr(C)]
pub struct Macro {
    name: Value,
    params: Value,
    template: Value,
    transformer: Cell<Value>,
}

impl Macro {
    /// A macro named by the symbol `name`, over the syntax objects `params` and
    /// `template`, with the slot `transformer` holds: nil for a macro no
    /// expansion has compiled.
    pub fn new(name: Value, params: Value, template: Value, transformer: Value) -> Self {
        Macro {
            name,
            params,
            template,
            transformer: Cell::new(transformer),
        }
    }

    /// The symbol the `defmacro` form names.
    pub fn name(&self) -> Value {
        self.name
    }

    /// The parameter list as written, a syntax object.
    pub fn params(&self) -> Value {
        self.params
    }

    /// The body, a syntax object.
    pub fn template(&self) -> Value {
        self.template
    }

    /// The compiled transformer, or nil until the first expansion fills it.
    pub fn transformer(&self) -> Value {
        self.transformer.get()
    }

    /// Write the slot. The store's edge is the caller's to record.
    pub(in crate::value) fn set_transformer(&self, closure: Value) {
        self.transformer.set(closure);
    }

    /// Each value this macro holds, the slot included, in field order.
    pub fn values(&self) -> [Value; 4] {
        [
            self.name,
            self.params,
            self.template,
            self.transformer.get(),
        ]
    }

    /// Each field where it lies in the object, in field order, for the layout
    /// probe and the image writer, which record where each one sits.
    pub(crate) fn slots(&self) -> [&Value; 4] {
        // Safe: only the fill writes the slot, and no reader of a field's
        // place runs during an expansion.
        let transformer = unsafe { &*self.transformer.as_ptr() };
        [&self.name, &self.params, &self.template, transformer]
    }
}
