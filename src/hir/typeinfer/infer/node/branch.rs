// audited: 2026-12-30
//! What a branch proves: the join over the arms the types let run, and the facts each arm knows.
//!
//! docs/impl/typeinfer/branch.md
//! docs/impl/typeinfer/facts.md

use super::super::super::fold::{Decider, Runs};
use super::*;
use crate::hir::pattern::HirPattern;

impl Infer<'_> {
    /// Reads a test against the types this pass holds.
    fn decider(&self) -> Decider<'_> {
        Decider::new(&self.hir_types, self.arena)
    }

    /// If — join the branches the test lets run, with guard narrowing on both
    /// sides. A branch a decided test rules out is still walked, because the
    /// fold may decline to delete it. The
    /// then-branch gets the condition's truthy facts (`(%int? x)` refines x to
    /// Int), and the else-branch its falsy facts (`(%not (number? b))` false
    /// means b is a number). A fact meets the binding's type, because a
    /// predicate refines a union (`Number ∧ Int = Int`), where a
    /// `match (type-of x)` arm below overrides it.
    pub(super) fn infer_if(&mut self, cond: &Hir, then_branch: &Hir, else_branch: &Hir) -> TyId {
        let cond_ty = self.infer(cond);
        self.hir_types.insert(cond.id, cond_ty);

        let runs = self.decider().runs(cond);
        let facts = self.guards().cond_facts(cond);

        let mark = self.facts_in_force();
        self.apply_facts(&facts.when_true);
        let then_ty = self.infer(then_branch);
        self.hir_types.insert(then_branch.id, then_ty);
        self.end_facts(mark);

        self.apply_facts(&facts.when_false);
        let else_ty = self.infer(else_branch);
        self.hir_types.insert(else_branch.id, else_ty);
        self.end_facts(mark);

        match runs {
            Runs::Then => then_ty,
            Runs::Else => else_ty,
            Runs::Both => self.interner.join(then_ty, else_ty),
            Runs::Neither => TypeInterner::BOTTOM,
        }
    }

    /// Match — the type-discriminating sibling of `If`. When the scrutinee is
    /// `(type-of <var>)`, a keyword-literal arm (`:@array`, `:@struct`, …)
    /// proves `<var>`'s concrete type and mutability inside that arm's body.
    /// That is the proof a monomorphic data op such as `%push-array-mut` needs
    /// (pinned by the `match_typeof_narrows_*` tests).
    ///
    /// Children are visited in `for_each_child` order: the value, then each
    /// guard and body. Each arm restores its narrowing, so it never leaks to a
    /// sibling. The node's type is the join of its arm bodies, so a dispatch
    /// that returns one type from every arm, as the stdlib `compare`'s `rank`
    /// returns an Int, carries that type to its callers. Where the subject's
    /// type decides the arm, the node takes that arm's type alone.
    pub(super) fn infer_match(
        &mut self,
        value: &Hir,
        arms: &[(HirPattern, Option<Hir>, Hir)],
    ) -> TyId {
        let val_ty = self.infer(value);
        self.hir_types.insert(value.id, val_ty);

        let live = self.decider().match_arm(value, arms);
        // A subject nothing has reached lets no arm run yet.
        let unreached = self.decider().reads_unreached(value);
        let subject = typeof_subject_binding(value, self.arena, &self.typeof_aliases);
        let mut arm_join = TypeInterner::BOTTOM;
        for (i, (pat, guard, body)) in arms.iter().enumerate() {
            if let Some(g) = guard {
                let g_ty = self.infer(g);
                self.hir_types.insert(g.id, g_ty);
            }
            // Narrow the scrutinee's binding to the arm's type for the body,
            // then restore. The arm overrides the binding's type rather than
            // meeting it: the runtime dispatch guarantees `x`'s type whenever
            // the arm runs. A parameter called elsewhere with a disjoint
            // container would meet to Bottom and leave the arm's op unproven
            // (pinned by
            // `match_typeof_arm_narrows_authoritatively_over_a_called_param`).
            // The override is sound because each keyword names one exact type.
            let mark = self.facts_in_force();
            if let Some((b, narrow_ty)) = subject.zip(pattern_type_keyword(pat)) {
                self.narrow(b, narrow_ty);
            }
            let body_ty = self.infer(body);
            self.hir_types.insert(body.id, body_ty);
            if live.is_none_or(|l| l == i) {
                arm_join = self.interner.join(arm_join, body_ty);
            }
            self.end_facts(mark);
        }
        if unreached {
            TypeInterner::BOTTOM
        } else if arms.is_empty() {
            TypeInterner::TOP
        } else {
            arm_join
        }
    }

    /// Cond — sequential If chain: each clause body gets its test's truthy
    /// facts; each later clause (and the else) additionally knows every
    /// earlier test was falsy. Result is the join of the bodies the tests let
    /// run, and of nil when there is no else: a cond whose clauses all fail is
    /// nil. A test certain to pass, or one nothing has reached, ends the join.
    pub(super) fn infer_cond(&mut self, clauses: &[(Hir, Hir)], else_branch: Option<&Hir>) -> TyId {
        let mut ty = TypeInterner::BOTTOM;
        let mut reached = true;
        let fallthrough = self.facts_in_force();
        for (test, body) in clauses {
            let test_ty = self.infer(test);
            self.hir_types.insert(test.id, test_ty);
            let runs = self.decider().runs(test);
            let facts = self.guards().cond_facts(test);
            let mark = self.facts_in_force();
            self.apply_facts(&facts.when_true);
            let body_ty = self.infer(body);
            self.hir_types.insert(body.id, body_ty);
            self.end_facts(mark);
            if reached && matches!(runs, Runs::Then | Runs::Both) {
                ty = self.interner.join(ty, body_ty);
            }
            reached = reached && matches!(runs, Runs::Else | Runs::Both);
            self.apply_facts(&facts.when_false);
        }
        let else_ty = match else_branch {
            Some(els) => {
                let else_ty = self.infer(els);
                self.hir_types.insert(els.id, else_ty);
                else_ty
            }
            None => TypeInterner::NIL,
        };
        if reached {
            ty = self.interner.join(ty, else_ty);
        }
        self.end_facts(fallthrough);
        ty
    }

    /// Begin/Block — the type is the last expression's. A statement proves
    /// the facts it leaves for every statement after it: a guard such as
    /// `(when (%not (number? b)) (break :out nil))` leaves the facts of the arm
    /// that falls through. A guard that raises leaves none, because a restart
    /// falls through it too. The facts end with the sequence, and the enclosing
    /// one reads again what this one leaves.
    pub(super) fn infer_sequence(&mut self, exprs: &[Hir]) -> TyId {
        let mut ty = TypeInterner::NIL;
        let mark = self.facts_in_force();
        for expr in exprs {
            ty = self.infer(expr);
            self.hir_types.insert(expr.id, ty);
            let facts = self.guards().after_statement(expr);
            self.apply_facts(&facts);
        }
        self.end_facts(mark);
        ty
    }

    /// Block — the block evaluates to its tail, or to the value of a `break`
    /// that names it, so its type joins the two.
    pub(super) fn infer_block(&mut self, id: crate::hir::expr::BlockId, body: &[Hir]) -> TyId {
        let outer = self.break_types.remove(&id);
        let tail = self.infer_sequence(body);
        let breaks = self.break_types.remove(&id).unwrap_or(TypeInterner::BOTTOM);
        if let Some(t) = outer {
            self.break_types.insert(id, t);
        }
        self.interner.join(tail, breaks)
    }

    /// Break — its value joins the block it names. The `break` itself leaves no
    /// value where it stands, so its own type is Bottom.
    pub(super) fn infer_break(&mut self, id: crate::hir::expr::BlockId, value: &Hir) -> TyId {
        let ty = self.infer(value);
        self.hir_types.insert(value.id, ty);
        let joined = match self.break_types.get(&id) {
            Some(t) => self.interner.join(*t, ty),
            None => ty,
        };
        self.break_types.insert(id, joined);
        TypeInterner::BOTTOM
    }

    /// And/Or — the form evaluates to one of its operands: `and` to the first
    /// falsy one, `or` to the first truthy one, else the last. So the type is
    /// the join of the operand types, as `If` joins its branches. An `(or a b)`
    /// of proven numbers proves a later `%`-intrinsic, and a mixed one does
    /// not. An empty `and` or `or` never reaches here: the analyzer emits a
    /// Bool literal for it.
    pub(super) fn infer_shortcircuit(&mut self, exprs: &[Hir]) -> TyId {
        let mut join = TypeInterner::BOTTOM;
        for child in exprs {
            let ty = self.infer(child);
            self.hir_types.insert(child.id, ty);
            join = self.interner.join(join, ty);
        }
        join
    }
}
