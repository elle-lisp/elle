// audited: 2026-11-29
//! Expand the code of a `match` form or a binding form, and leave each pattern as written.
//!
//! docs/match.md
//! docs/destructuring.md

use super::*;

impl Expander {
    /// Expand `(match value pattern [when guard] body ...)`. A pattern is not
    /// code, so a list pattern headed by a macro's name binds that name. The
    /// arms split as `Analyzer::analyze_match` splits them, so a guard here is
    /// a guard there, and a malformed arm reaches the analyzer as written.
    pub(super) fn expand_match(
        &mut self,
        items: &[Syntax],
        node: &Syntax,
        symbols: &mut SymbolTable,
        vm: &mut VM,
    ) -> Result<Syntax, String> {
        let Some((value, arms)) = items[1..].split_first() else {
            return Ok(*node);
        };
        let mut out = Vec::with_capacity(items.len());
        out.push(items[0]);
        out.push(self.expand(*value, symbols, vm)?);
        let mut i = 0;
        while i < arms.len() {
            out.push(arms[i]);
            if i + 3 < arms.len() && arms[i + 1].as_symbol() == Some("when") {
                out.push(arms[i + 1]);
                out.push(self.expand(arms[i + 2], symbols, vm)?);
                i += 2;
            }
            if let Some(body) = arms.get(i + 1) {
                out.push(self.expand(*body, symbols, vm)?);
            }
            i += 2;
        }
        Ok(self.rebuilt(node, &out))
    }

    /// Expand `(let bindings body ...)`, `letrec` alike, `(def pattern
    /// value)`, `var` alike, and `(fn params body ...)`. The second item binds,
    /// so it stays as written, except that each value of a `let` or `letrec`
    /// bindings list expands. Every later item expands as a body form does.
    pub(super) fn expand_binder(
        &mut self,
        items: &[Syntax],
        node: &Syntax,
        symbols: &mut SymbolTable,
        vm: &mut VM,
    ) -> Result<Syntax, String> {
        let Some((binder, body)) = items[1..].split_first() else {
            return Ok(*node);
        };
        let mut out = Vec::with_capacity(items.len());
        out.push(items[0]);
        out.push(match items[0].as_symbol() {
            Some("let" | "letrec") => self.expand_bindings(binder, symbols, vm)?,
            _ => *binder,
        });
        for form in body {
            self.expand_into(*form, &mut out, symbols, vm)?;
        }
        Ok(self.rebuilt(node, &out))
    }

    /// Expand each value of a bindings list, the item at each odd index, and
    /// leave each pattern. A bindings list that is neither a list nor an array
    /// reaches the analyzer as written, which refuses it.
    fn expand_bindings(
        &mut self,
        bindings: &Syntax,
        symbols: &mut SymbolTable,
        vm: &mut VM,
    ) -> Result<Syntax, String> {
        let (SyntaxKind::List(items) | SyntaxKind::Array(items)) = &bindings.kind else {
            return Ok(*bindings);
        };
        let mut out = Vec::with_capacity(items.len());
        for (i, item) in items.iter().enumerate() {
            out.push(if i % 2 == 1 {
                self.expand(*item, symbols, vm)?
            } else {
                *item
            });
        }
        Ok(self.rebuilt(bindings, &out))
    }

    /// `node` again over `items`, with its span and its scopes.
    fn rebuilt(&self, node: &Syntax, items: &[Syntax]) -> Syntax {
        Syntax::with_scope_slice(
            node.kind.rebuild(&self.arena, items),
            node.span,
            node.scope_slice(),
        )
    }
}
