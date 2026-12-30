// audited: 2026-12-30
//! The expander's macro table: defining a macro, finding it by name, and dropping every handle.
//!
//! src/syntax/expand/overview.md
//! docs/macros/values.md

use super::{Expander, MacroDef, MacroParams};
use crate::symbol::SymbolTable;
use crate::syntax::Syntax;
use crate::value::SymbolId;
use std::collections::HashMap;

impl Expander {
    /// Define the macro `name` over `params` and `template`, copied into a
    /// region of its own (docs/macros/values.md). The macro's name is a symbol,
    /// which names a hash, so `symbols` learns its spelling here.
    pub fn define_macro(
        &mut self,
        symbols: &mut SymbolTable,
        name: &str,
        params: MacroParams,
        template: Syntax,
    ) {
        symbols.intern(name);
        // Safe: `new`'s contract keeps the heap alive for the expander, and
        // the instance drops the heap after every handle.
        let heap = self.arena.heap_ptr();
        self.insert_macro(unsafe { MacroDef::define(heap, name, params, template) });
    }

    /// Enter `def` in the table under its name, as it stands: a boot image's
    /// macro, which lives in the hydrated region.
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

    /// Merge macro definitions from another Expander. Existing macros
    /// with the same name are overwritten. A REPL line's expander takes the
    /// macros earlier lines defined this way.
    pub fn merge_macros(&mut self, other: &HashMap<SymbolId, MacroDef>) {
        for (&name, def) in other {
            self.macros.insert(name, def.clone());
        }
    }

    /// Drop every macro handle. The instance's master expander drops after
    /// teardown has counted the residue, so `CompileCtx::release` calls this
    /// first (docs/macros/values.md).
    pub fn release_macros(&mut self) {
        self.macros.clear();
    }
}
