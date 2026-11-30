// audited: 2026-11-29
//! What a branch, an `and`, an `or`, a sequence and a `let` prove from their parts, and the later part that ends a fact.
//!
//! docs/impl/typeinfer/facts.md

use super::sides::{Side, Sides};
use super::*;

/// A `let` binding the condition introduced around the part being read, with
/// its init and the body it scopes. A condition that reads such a local proves
/// what the init proved, less what the body may change.
pub(super) type Scoped<'h> = (Binding, &'h Hir, &'h Hir);

/// One arm of a branch: what it proves, and the code it runs after the test.
type Arm<'a> = (Sides, &'a [&'a Hir]);

impl Guards<'_> {
    /// What `cond` proves, by truth value. `env` holds the `let` bindings the
    /// condition introduced around the part being read, so a guard written with
    /// `not` or `integer?` still narrows once both are grafted.
    pub(super) fn facts_in<'h>(&self, cond: &'h Hir, env: &mut Vec<Scoped<'h>>) -> Sides {
        if diverges(cond) {
            return Sides::never();
        }
        let cond = unwrap_anf_let(cond);
        match &cond.kind {
            HirKind::Bool(b) => Sides::constant(*b),
            HirKind::Nil => Sides::constant(false),
            HirKind::Int(_)
            | HirKind::Float(_)
            | HirKind::String(_)
            | HirKind::Keyword(_)
            | HirKind::EmptyList => Sides::constant(true),
            HirKind::Var(b) => match env.iter().rev().find(|(x, _, _)| x == b) {
                Some(&(_, init, body)) => {
                    let read = self.facts_in(init, env);
                    self.side_past(read, &[body])
                }
                None => Sides::none(),
            },
            HirKind::Let { bindings, body } => {
                let depth = env.len();
                env.extend(bindings.iter().map(|(b, init)| (*b, init, &**body)));
                let facts = self.facts_in(body, env);
                env.truncate(depth);
                facts
            }
            HirKind::If {
                cond: test,
                then_branch,
                else_branch,
            } => {
                let test = self.facts_in(test, env);
                let then = self.facts_in(then_branch, env);
                let els = self.facts_in(else_branch, env);
                self.branch(test, (then, &[&**then_branch]), (els, &[&**else_branch]))
            }
            HirKind::And(items) => self.and(items, env),
            HirKind::Or(items) => self.or(items, env),
            HirKind::Begin(xs) => self.sequence(xs, env),
            _ => self.leaf(cond, env),
        }
    }

    /// The facts a statement leaves for the statements after it: a branch
    /// leaves what every arm that falls through it leaves, and a sequence
    /// what its statements leave.
    pub(in crate::hir::typeinfer) fn after_statement(&self, stmt: &Hir) -> Vec<Fact> {
        match &stmt.kind {
            HirKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let test = self.facts_in(cond, &mut Vec::new());
                let arm = |tested: Side, arm: &Hir| -> Side {
                    if diverges(arm) {
                        return None;
                    }
                    let mut facts = self.past(tested?, &[arm]);
                    facts.extend(self.after_statement(arm));
                    Some(facts)
                };
                self.either([arm(test.truthy, then_branch), arm(test.falsy, else_branch)])
                    .unwrap_or_default()
            }
            HirKind::Begin(xs) => self.leave(xs, &[]).unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// The facts `stmts` leave for the code after them, `rest` included, or
    /// `None` when one of them never falls through. Each statement's facts end
    /// at a later statement that may change their binding.
    fn leave(&self, stmts: &[Hir], rest: &[&Hir]) -> Side {
        let mut left = Vec::new();
        for (k, stmt) in stmts.iter().enumerate() {
            if diverges(stmt) {
                return None;
            }
            let later: Vec<&Hir> = stmts[k + 1..].iter().chain(rest.iter().copied()).collect();
            left.extend(self.past(self.after_statement(stmt), &later));
        }
        Some(left)
    }

    /// A sequence used as a condition proves what its statements leave and
    /// what its last form proves.
    fn sequence<'h>(&self, xs: &'h [Hir], env: &mut Vec<Scoped<'h>>) -> Sides {
        let Some((last, stmts)) = xs.split_last() else {
            return Sides::none();
        };
        let Some(left) = self.leave(stmts, &[last]) else {
            return Sides::never();
        };
        let tail = self.facts_in(last, env);
        let with = |side: Side| {
            side.map(|mut facts| {
                facts.extend(left.iter().copied());
                facts
            })
        };
        Sides {
            truthy: with(tail.truthy),
            falsy: with(tail.falsy),
        }
    }

    /// `(and a b …)` is the branch `(if a (and b …) a)`: a falsy `a` is the
    /// value, and nothing runs after its test.
    fn and<'h>(&self, items: &'h [Hir], env: &mut Vec<Scoped<'h>>) -> Sides {
        let Some((first, rest)) = items.split_first() else {
            return Sides::constant(true);
        };
        let head = self.facts_in(first, env);
        if rest.is_empty() {
            return head;
        }
        let later: Vec<&Hir> = rest.iter().collect();
        let tail = self.and(rest, env);
        self.branch(head, (tail, &later), (Sides::constant(false), &[]))
    }

    /// `(or a b …)` is the branch `(if a a (or b …))`.
    fn or<'h>(&self, items: &'h [Hir], env: &mut Vec<Scoped<'h>>) -> Sides {
        let Some((first, rest)) = items.split_first() else {
            return Sides::constant(false);
        };
        let head = self.facts_in(first, env);
        if rest.is_empty() {
            return head;
        }
        let later: Vec<&Hir> = rest.iter().collect();
        let tail = self.or(rest, env);
        self.branch(head, (Sides::constant(true), &[]), (tail, &later))
    }

    /// A branch proves a fact for one truth value of its result when every arm
    /// that can give that value proves it. An arm's side is the test's facts
    /// for that arm, less what the arm may change, and what the arm proves.
    fn branch(&self, test: Sides, then: Arm<'_>, els: Arm<'_>) -> Sides {
        let then_test = test.truthy.map(|facts| self.past(facts, then.1));
        let else_test = test.falsy.map(|facts| self.past(facts, els.1));
        let side = |tested: &Side, arm: Side| -> Side {
            let mut facts = tested.clone()?;
            facts.extend(arm?);
            Some(facts)
        };
        Sides {
            truthy: self.either([
                side(&then_test, then.0.truthy),
                side(&else_test, els.0.truthy),
            ]),
            falsy: self.either([
                side(&then_test, then.0.falsy),
                side(&else_test, els.0.falsy),
            ]),
        }
    }

    /// `sides`, less the facts `later` may change.
    fn side_past(&self, sides: Sides, later: &[&Hir]) -> Sides {
        Sides {
            truthy: sides.truthy.map(|facts| self.past(facts, later)),
            falsy: sides.falsy.map(|facts| self.past(facts, later)),
        }
    }

    /// `facts`, less each one whose binding some code in `later` may change.
    fn past(&self, mut facts: Vec<Fact>, later: &[&Hir]) -> Vec<Fact> {
        facts.retain(|f| !later.iter().any(|h| self.changes(f.binding(), h)));
        facts
    }

    /// Whether running `h` may change `b`: a write to it, or a call or an
    /// `emit` while `b` is shared. A lambda's body runs only when it is
    /// called, which a call covers.
    fn changes(&self, b: Binding, h: &Hir) -> bool {
        let shared = is_shared(b, self.arena, self.captured);
        let here = match &h.kind {
            HirKind::Assign { target, .. }
            | HirKind::Define {
                binding: target, ..
            } => *target == b,
            HirKind::SetCell { cell, .. } => matches!(cell.kind, HirKind::Var(c) if c == b),
            HirKind::Destructure { pattern, .. } => pattern.bindings().bindings.contains(&b),
            HirKind::Call { func, .. } => shared && !runs_no_elle(func, self.arena),
            HirKind::Emit { .. } => shared,
            HirKind::Lambda(_) => return false,
            _ => false,
        };
        let mut found = here;
        h.for_each_child(|c| found = found || self.changes(b, c));
        found
    }
}
