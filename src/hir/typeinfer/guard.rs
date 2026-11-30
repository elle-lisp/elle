// audited: 2026-11-29
//! Guard-fact extraction: what a condition proves about bindings, and what a statement leaves after it.
//!
//! docs/impl/typeinfer/facts.md
//! docs/intrinsics.md
//! docs/impl/graft.md
//!
//! One recognizer serves every consumer of guard knowledge:
//!
//! - `infer.rs` narrows types inside a branch, and across the rest of a
//!   sequence after a statement that leaves facts. After
//!   `(when (%not (number? b)) (error …))`, `b` is a Number, because every
//!   path where it is not has diverged.
//! - `contract.rs` tracks nonzero facts for the `%div`/`%rem`/`%mod` divisor
//!   obligation, with the same reading of branches and fall-through.
//! - The fold reads the predicate types to decide a type test.
//!
//! A condition yields two fact sets: what holds when it is truthy and what
//! holds when it is falsy, held in `sides`. `leaf` reads one test, and
//! `compose` builds the sets of a branch, an `and`, an `or`, a sequence and a
//! `let` from their parts, ending a fact at a later part that may change its
//! binding.

use super::*;
use rustc_hash::FxHashSet;

mod compose;
mod leaf;
mod sides;
pub(super) use leaf::{intrinsic_predicate_type, named_predicate_type};

/// One thing a condition proves about one binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fact {
    /// The binding's value satisfies this type (meet with the accumulated type).
    TypeIs(Binding, TyId),
    /// The binding's value is a number ≠ 0 (the div-family divisor obligation).
    Nonzero(Binding),
}

impl Fact {
    /// The binding the fact is about.
    fn binding(&self) -> Binding {
        match self {
            Fact::TypeIs(b, _) | Fact::Nonzero(b) => *b,
        }
    }

    /// Whether `other` is the same kind of fact about the same binding.
    fn same_kind(&self, other: &Fact) -> bool {
        match (self, other) {
            (Fact::TypeIs(a, _), Fact::TypeIs(b, _)) | (Fact::Nonzero(a), Fact::Nonzero(b)) => {
                a == b
            }
            _ => false,
        }
    }
}

/// The facts a condition proves, split by its truth value.
#[derive(Debug, Default)]
pub(super) struct CondFacts {
    pub when_true: Vec<Fact>,
    pub when_false: Vec<Fact>,
}

/// What a guard reads besides the tree: the binding arena, what the innermost
/// lambda the walk stands in captures, and the lattice. `captured` decides
/// which bindings a call or an `emit` inside a condition may change.
pub(super) struct Guards<'a> {
    arena: &'a BindingArena,
    captured: &'a FxHashSet<Binding>,
    interner: &'a TypeInterner,
}

impl<'a> Guards<'a> {
    pub(super) fn new(
        arena: &'a BindingArena,
        captured: &'a FxHashSet<Binding>,
        interner: &'a TypeInterner,
    ) -> Self {
        Guards {
            arena,
            captured,
            interner,
        }
    }

    /// Extract the facts `cond` proves, by truth value. A truth value no path
    /// through `cond` gives proves nothing here.
    pub(super) fn cond_facts(&self, cond: &Hir) -> CondFacts {
        let sides = self.facts_in(cond, &mut Vec::new());
        CondFacts {
            when_true: sides.truthy.unwrap_or_default(),
            when_false: sides.falsy.unwrap_or_default(),
        }
    }
}

/// Does this expression never fall through to the next statement — every path
/// through it raises or transfers control?
///
/// The diverging leaf is an `emit` that carries `:error`; `break` and `recur`
/// transfer control. This makes a guard's fall-through narrowing sound: after
/// `(when (%not (number? b)) (error …))`, every continuation where `b` is not
/// a number has left the straight-line path.
///
/// A `let` runs its inits before its body, so a diverging init diverges the
/// form. The ANF lift names a raise that way: `(let [t (error …)] t)`.
/// A `block` that a `break` inside it names falls through to the statement
/// after it, whatever its tail does.
pub(super) fn diverges(h: &Hir) -> bool {
    match &h.kind {
        HirKind::Emit { signal, .. } => signal.intersects(crate::value::SIG_ERROR),
        HirKind::Begin(xs) => xs.last().is_some_and(diverges),
        HirKind::Block { block_id, body, .. } => {
            body.last().is_some_and(diverges) && !body.iter().any(|s| breaks_to(s, *block_id))
        }
        HirKind::Let { bindings, body } | HirKind::Letrec { bindings, body } => {
            bindings.iter().any(|(_, init)| diverges(init)) || diverges(body)
        }
        HirKind::If {
            then_branch,
            else_branch,
            ..
        } => diverges(then_branch) && diverges(else_branch),
        HirKind::Break { .. } | HirKind::Recur { .. } => true,
        HirKind::Return { value } => diverges(value),
        _ => false,
    }
}

/// Does a `break` inside `h` name the block `id`? A `break` never crosses a
/// function boundary, so a lambda's body is not searched.
fn breaks_to(h: &Hir, id: crate::hir::expr::BlockId) -> bool {
    match &h.kind {
        HirKind::Break { block_id, .. } if *block_id == id => true,
        HirKind::Lambda(_) => false,
        _ => {
            let mut found = false;
            h.for_each_child(|c| found = found || breaks_to(c, id));
            found
        }
    }
}
