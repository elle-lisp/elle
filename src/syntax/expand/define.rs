// audited: 2026-11-29
//! `defmacro`: check a definition's name and parameter list, and register it.
//!
//! docs/macros.md

use super::*;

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
    ) -> Result<Syntax, String> {
        // Syntax: (defmacro name (params...) body)
        if items.len() != 4 {
            return Err(format!(
                "{}: defmacro requires exactly 3 arguments (name, parameters, body)",
                span
            ));
        }

        // Get macro name
        let name = items[1]
            .as_symbol()
            .ok_or_else(|| format!("{}: macro name must be a symbol", span))?
            .to_string();

        // Get parameter list
        let params_syntax = items[2].as_list_or_tuple().ok_or_else(|| {
            if matches!(items[2].kind, SyntaxKind::ArrayMut(_)) {
                format!(
                    "{}: macro parameters must use (...) or [...], not @[...]",
                    items[2].span
                )
            } else {
                format!(
                    "{}: macro parameters must be a list (...) or [...], got {}",
                    items[2].span,
                    items[2].kind_label()
                )
            }
        })?;

        let collector = params_syntax
            .iter()
            .filter_map(Syntax::as_symbol)
            .find(|p| KEYWORD_COLLECTORS.contains(p));
        if let Some(collector) = collector {
            return Err(format!(
                "{}: macro parameters take no {}, because each argument is a syntax object",
                items[2].span, collector
            ));
        }

        // Copy the parameter list and the body template into the template
        // arena: a `MacroDef` outlives the compilation unit that defined it,
        // and the working arena these trees came from dies with that unit
        // (docs/impl/syntax.md).
        let params = MacroParams::new(items[2].copy_into(&self.templates));
        let template = items[3].copy_into(&self.templates);
        self.define_macro(MacroDef::new(name, params, template));

        // Return nil - the macro definition itself doesn't produce code
        Ok(Syntax::new(SyntaxKind::Nil, *span))
    }
}
