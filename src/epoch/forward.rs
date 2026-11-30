// audited: 2026-11-30
//! The epoch 18 rule: each read in a function of a name its body defines after the function, which the compiler refuses.
//!
//! docs/epochs/bodies.md
//! docs/bindings.md
//!
//! The rule changes no form. [`bodies`] finds each body, [`reading`] the
//! forward reads in one, and [`scan`] where a form reads a name. Migration runs
//! before expansion, so all three read special forms alone: a list whose head
//! names no special form, and no def of the body, may be a macro call, and they
//! read no part of it.

use super::placement::{is_begin, Def, Kind};
use super::rules::{migrations_in_range, MigrationRule};
use crate::hir::analyze::forms::registry::special_form;
use crate::syntax::{Span, Syntax};

mod bodies;
mod reading;
mod scan;

/// A forward read, which the compiler refuses and `elle rewrite` names.
pub(crate) struct Refusal {
    pub span: Span,
    pub message: String,
}

/// Whether migrating from epoch `from` to epoch `to` crosses the epoch that
/// adds the rule.
pub fn applies(from: u64, to: u64) -> bool {
    migrations_in_range(from, to)
        .flat_map(|m| m.rules.iter())
        .any(|rule| matches!(rule, MigrationRule::DefsBeforeReads))
}

/// Each forward read in `forms`, a file's top-level forms, in the order of the
/// walk: an outer body's before an inner one's.
pub(crate) fn refusals(forms: &[Syntax]) -> Vec<Refusal> {
    let mut out = Vec::new();
    bodies::each(forms, &mut |body| {
        out.extend(reading::forward(body).into_iter().map(|read| Refusal {
            span: read.at,
            message: format!(
                "'{}' is read before its def, and from epoch 18 a name exists only from its def onward",
                read.name
            ),
        }));
    });
    out
}

/// `node` as a def the rule reads: a `def` or a `var`. A `defn` is a macro
/// call.
fn def_of(node: &Syntax) -> Option<Def<'_>> {
    Def::of(node).filter(|def| def.kind != Kind::Defn)
}

/// The name of the special form `items` makes, or `None` when its head names
/// none.
fn special(items: &[Syntax]) -> Option<&str> {
    items
        .first()?
        .as_symbol()
        .filter(|head| special_form(head).is_some())
}

/// The forms of a body, through every `begin` that stands directly in it.
fn flat(forms: &[Syntax]) -> Vec<&Syntax> {
    let mut out = Vec::new();
    for form in forms {
        if is_begin(form) {
            out.extend(flat(&form.kind.children()[1..]));
        } else {
            out.push(form);
        }
    }
    out
}
