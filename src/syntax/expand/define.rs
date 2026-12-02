// audited: 2026-12-01
//! `defmacro`: check a definition's name and parameter list, and register it.
//!
//! docs/macros.md

use super::*;
use crate::error::LResult;

/// The collectors a macro's parameter list may not name: each reads keyword
/// arguments, and every argument of a macro call is a syntax object.
const KEYWORD_COLLECTORS: [&str; 2] = ["&keys", "&named"];

impl Expander {
    /// Handle `(defmacro name (params...) body)`, and its alias `define-macro`.
    ///
    /// The parameter list is kept as written, for the transformer's `fn` to
    /// take, so `fn` refuses a list it cannot bind when the first call
    /// compiles the transformer.
    pub(super) fn handle_defmacro(
        &mut self,
        items: &[Syntax],
        span: &Span,
        symbols: &mut SymbolTable,
    ) -> LResult<Syntax> {
        // Syntax: (defmacro name (params...) body)
        if items.len() != 4 {
            return Err(
                span.compile_err("defmacro requires exactly 3 arguments (name, parameters, body)")
            );
        }

        // Get macro name
        let name = items[1]
            .as_symbol()
            .ok_or_else(|| span.compile_err("macro name must be a symbol"))?
            .to_string();

        // Get parameter list
        let params_syntax = items[2].as_list_or_tuple().ok_or_else(|| {
            if matches!(items[2].kind, SyntaxKind::ArrayMut(_)) {
                items[2]
                    .span
                    .compile_err("macro parameters must use (...) or [...], not @[...]")
            } else {
                items[2].span.compile_err(format!(
                    "macro parameters must be a list (...) or [...], got {}",
                    items[2].kind_label()
                ))
            }
        })?;

        let collector = params_syntax
            .iter()
            .filter_map(Syntax::as_symbol)
            .find(|p| KEYWORD_COLLECTORS.contains(p));
        if let Some(collector) = collector {
            return Err(items[2].span.compile_err(format!(
                "macro parameters take no {}, because each argument is a syntax object",
                collector
            )));
        }

        self.define_macro(symbols, &name, MacroParams::new(items[2]), items[3]);

        // Return nil - the macro definition itself doesn't produce code
        Ok(Syntax::new(SyntaxKind::Nil, *span))
    }
}
