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

use super::names::bound;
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

/// A `def` or `var` form. A `defn` is a macro call, which the rule reads no
/// part of.
#[derive(Clone, Copy)]
struct Def<'t> {
    /// The form's elements: the head, the name or pattern, then the value.
    items: &'t [Syntax],
}

impl<'t> Def<'t> {
    /// `node` as a def, or `None` when it is no `def` or `var` of two operands.
    fn of(node: &'t Syntax) -> Option<Def<'t>> {
        let items = node.as_list()?;
        let head = items.first()?.as_symbol()?;
        (matches!(head, "def" | "var") && items.len() == 3).then_some(Def { items })
    }

    /// The value the def binds.
    fn value(&self) -> &'t Syntax {
        &self.items[2]
    }

    /// The names the def binds, or none when a template fills one in.
    fn names(&self) -> Vec<&'t str> {
        bound(&self.items[1]).unwrap_or_default()
    }
}

/// Whether `node` is a `begin` or `do`, which opens no scope.
fn is_begin(node: &Syntax) -> bool {
    matches!(
        node.as_list()
            .and_then(<[Syntax]>::first)
            .and_then(Syntax::as_symbol),
        Some("begin" | "do")
    )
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
