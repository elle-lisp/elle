// audited: 2026-11-28
//! Expand a `match` form's value, guards and bodies, and leave each pattern as written.
//!
//! docs/match.md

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
        Ok(Syntax::with_scope_slice(
            SyntaxKind::List(self.arena.nodes(&out)),
            node.span,
            node.scope_slice(),
        ))
    }
}
