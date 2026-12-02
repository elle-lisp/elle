// audited: 2026-12-01
//! begin-for-syntax: compile-time definition evaluation.
//!
//! docs/macros.md
//!
//! Evaluates `(def <symbol> <expr>)` forms at expansion time and stores
//! the results in `Expander.compile_time_env`. The forms produce no
//! runtime code — `begin-for-syntax` expands to nil.
//!
//! Only `(def <symbol> <expr>)` is supported. Destructuring defs, `var`
//! forms, and bare expressions are rejected with a clear error.

use super::Expander;
use crate::error::LResult;
use crate::symbol::SymbolTable;
use crate::syntax::{Span, Syntax, SyntaxKind};
use crate::vm::VM;

impl Expander {
    /// Handle `(begin-for-syntax form ...)`.
    ///
    /// Each form must be `(def <symbol> <expr>)`. The value expression is
    /// compiled and executed via `eval_syntax`, and the result is stored in
    /// `self.compile_time_env` under the symbol name. Returns `nil`.
    pub(super) fn handle_begin_for_syntax(
        &mut self,
        items: &[Syntax],
        span: &Span,
        symbols: &mut SymbolTable,
        vm: &mut VM,
    ) -> LResult<Syntax> {
        // items[0] is the `begin-for-syntax` symbol; items[1..] are the forms.
        for form in &items[1..] {
            self.process_bfs_form(form, span, symbols, vm)?;
        }
        Ok(Syntax::new(SyntaxKind::Nil, *span))
    }

    fn process_bfs_form(
        &mut self,
        form: &Syntax,
        outer_span: &Span,
        symbols: &mut SymbolTable,
        vm: &mut VM,
    ) -> LResult<()> {
        // Form must be a list starting with `def`.
        let parts = match form.as_list() {
            Some(p) => p,
            None => {
                return Err(form
                    .span
                    .compile_err("begin-for-syntax: only (def <symbol> <expr>) is supported"))
            }
        };

        // Must be exactly (def <symbol> <expr>) — 3 elements.
        if parts.len() != 3 || parts[0].as_symbol() != Some("def") {
            return Err(form
                .span
                .compile_err("begin-for-syntax: only (def <symbol> <expr>) is supported"));
        }

        // Name at position 1 must be a plain symbol (no destructuring).
        let name = match parts[1].as_symbol() {
            Some(n) => n.to_string(),
            None => {
                return Err(parts[1].span.compile_err(format!(
                    "begin-for-syntax: binding name must be a plain symbol, got {}",
                    parts[1].kind_label()
                )))
            }
        };

        // Value expression at position 2. Do NOT pre-expand — eval_syntax
        // calls expander.expand() internally. Pre-expanding would double-expand.
        let value_syntax = parts[2];

        // Evaluate the value expression in the macro VM.
        let value = self
            .eval_at_expansion(value_syntax, symbols, vm)
            .map_err(|e| {
                outer_span.compile_err(format!(
                    "begin-for-syntax: error evaluating def {}: {}",
                    name,
                    e.description()
                ))
            })?;

        // Store in compile-time environment.
        self.compile_time_env.insert(name, value);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
