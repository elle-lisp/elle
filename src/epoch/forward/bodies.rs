// audited: 2026-11-30
//! Every body the epoch 18 rule reads in a file: the file's own forms, and each body a special form holds.
//!
//! docs/epochs/bodies.md

use super::special;
use crate::syntax::{Syntax, SyntaxKind};

/// What [`each`] calls with each body's forms.
type Visit<'t, 'v> = dyn FnMut(&'t [Syntax]) + 'v;

/// Call `visit` with the forms of each body in `forms`, the file's first, and
/// an outer body before the bodies inside it.
pub(super) fn each<'t>(forms: &'t [Syntax], visit: &mut Visit<'t, '_>) {
    visit(forms);
    for form in forms {
        node(form, visit);
    }
}

/// Visit each body in `node`. A list whose head names no special form may be
/// a macro call, so the walk does not enter it.
fn node<'t>(node: &'t Syntax, visit: &mut Visit<'t, '_>) {
    match &node.kind {
        SyntaxKind::Quote(_) => return,
        SyntaxKind::List(items) if items.first().is_some_and(|h| h.as_symbol().is_some()) => {
            match special(items) {
                None | Some("quote") => return,
                Some("fn" | "let" | "letrec" | "parameterize") => {
                    visit(items.get(2..).unwrap_or_default())
                }
                Some("block") => visit(&items[1..]),
                Some(_) => {}
            }
        }
        _ => {}
    }
    for child in node.kind.children() {
        self::node(child, visit);
    }
}
