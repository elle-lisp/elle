// audited: 2026-12-01
//! Expand the elements of a list, array, struct or set literal, and splice an include among them.
//!
//! docs/include.md

use super::*;
use crate::error::LResult;

impl Expander {
    /// Expand every element of `node`, a list, array, struct or set literal,
    /// and rebuild it over what they expand to. An element that is an include
    /// becomes the forms of its file.
    pub(super) fn expand_seq(
        &mut self,
        node: &Syntax,
        symbols: &mut SymbolTable,
        vm: &mut VM,
    ) -> LResult<Syntax> {
        let items = node.kind.children();
        let mut expanded = Vec::with_capacity(items.len());
        for item in items {
            self.expand_into(*item, &mut expanded, symbols, vm)?;
        }
        Ok(self.rebuilt(node, &expanded))
    }

    /// `node` again over `items`, with its kind, its span and its scopes. The
    /// rebuilt node shares `node`'s scope slice rather than copying it, since
    /// both live in this expansion's working arena.
    pub(super) fn rebuilt(&self, node: &Syntax, items: &[Syntax]) -> Syntax {
        Syntax::with_scope_slice(
            node.kind.rebuild(&self.arena, items),
            node.span,
            node.scope_slice(),
        )
    }
}
