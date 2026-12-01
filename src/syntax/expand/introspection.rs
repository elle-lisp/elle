// audited: 2026-12-01
//! Macro introspection: `macro?` and `expand-macro`, answered at expansion.
//!
//! docs/macros.md

use super::Expander;
use crate::symbol::SymbolTable;
use crate::syntax::{Span, Syntax, SyntaxKind};
use crate::vm::VM;

impl Expander {
    /// Handle (macro? symbol) - returns true if symbol is a defined macro, false otherwise
    ///
    /// This is handled at expansion time because:
    /// 1. The Expander knows which macros are defined
    /// 2. The symbol would otherwise be resolved as a variable by the analyzer
    pub(super) fn handle_macro_predicate(
        &self,
        items: &[Syntax],
        span: &Span,
    ) -> Result<Syntax, String> {
        // Syntax: (macro? symbol)
        if items.len() != 2 {
            return Err(format!(
                "{}: macro? requires exactly 1 argument, got {}",
                span,
                items.len() - 1
            ));
        }

        // The argument should be a symbol (not quoted - we check the raw symbol name)
        let is_macro = if let Some(name) = items[1].as_symbol() {
            self.lookup_macro(name).is_some()
        } else {
            // Not a symbol - return false
            false
        };

        Ok(Syntax::new(SyntaxKind::Bool(is_macro), *span))
    }

    /// Handle (expand-macro '(macro-call ...)) - returns the expanded form as data
    ///
    /// This expands the quoted form and wraps the result in a quote so it becomes
    /// data at runtime rather than being executed.
    pub(super) fn handle_expand_macro(
        &mut self,
        items: &[Syntax],
        span: &Span,
        symbols: &mut SymbolTable,
        vm: &mut VM,
    ) -> Result<Syntax, String> {
        // Syntax: (expand-macro '(form ...))
        if items.len() != 2 {
            return Err(format!(
                "{}: expand-macro requires exactly 1 argument, got {}",
                span,
                items.len() - 1
            ));
        }

        // The reader builds a quote node for `'form` and for `(quote form)`.
        let form = match &items[1].kind {
            SyntaxKind::Quote(inner) => **inner,
            _ => {
                return Err(format!(
                    "{}: expand-macro expects a quoted form, got {}",
                    items[1].span,
                    items[1].kind_label()
                ))
            }
        };

        // Expand the form (this will trigger macro expansion if it's a macro call)
        let expanded = self.expand_learned(form, symbols, vm)?;

        // Wrap the result in a quote so it becomes data at runtime
        Ok(Syntax::quote(&self.arena(), expanded, *span))
    }
}
