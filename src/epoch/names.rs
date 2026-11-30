// audited: 2026-11-30
//! The names a binding pattern binds, and whether a symbol reads a name, as the epoch 16 fold and the epoch 18 rule ask.
//!
//! docs/epochs.md
//! docs/epochs/bodies.md

use crate::syntax::{Syntax, SyntaxKind};

/// The names a binding pattern binds, each without its `@`, or `None` when a
/// template fills one in.
pub(super) fn bound(pattern: &Syntax) -> Option<Vec<&str>> {
    let mut names = Vec::new();
    collect(pattern, &mut names).then_some(names)
}

/// Push the names `pattern` binds onto `names`. False at an unquote.
fn collect<'t>(pattern: &'t Syntax, names: &mut Vec<&'t str>) -> bool {
    match &pattern.kind {
        SyntaxKind::Symbol(s) => {
            let name = s.as_str();
            let name = name.strip_prefix('@').unwrap_or(name);
            if !matches!(name, "_" | "&" | "&opt" | "&keys" | "&named" | ".") {
                names.push(name);
            }
            true
        }
        SyntaxKind::Unquote(_) | SyntaxKind::UnquoteSplicing(_) => false,
        SyntaxKind::Quote(_) => true,
        kind => kind.children().iter().all(|c| collect(c, names)),
    }
}

/// Whether the symbol `symbol` reads `name`: the name itself, or a qualified
/// symbol whose first segment it is, as `x:key` reads `x`.
pub(super) fn names_read(symbol: &str, name: &str) -> bool {
    symbol
        .strip_prefix(name)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
}

/// `names` without each of `hidden`.
pub(super) fn without<'t>(names: &[&'t str], hidden: &[&str]) -> Vec<&'t str> {
    names
        .iter()
        .copied()
        .filter(|n| !hidden.contains(n))
        .collect()
}
