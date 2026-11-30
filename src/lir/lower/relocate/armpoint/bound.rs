// audited: 2026-11-29
//! The arm points of a binder's branch init, which a tail call that reads the binding whole claims.
//!
//! docs/impl/region/bound.md

use super::*;

/// A binder whose branch init one of the function's tail calls reads whole.
pub(crate) struct BoundOperand {
    /// The init, under whose HirId its arms record their ends.
    init: HirId,
    /// The regions an evaluation after the binder reads, by any name but the
    /// binding's own.
    later: FxHashSet<Region>,
}

/// Every binding a tail call of the function `h` belongs to reads as a whole
/// argument. A nested lambda is a function of its own.
fn tail_call_operands(h: &Hir, out: &mut FxHashSet<Binding>) {
    match &h.kind {
        HirKind::Lambda(_) => return,
        HirKind::Call {
            args,
            is_tail: true,
            ..
        } => {
            for a in args.iter().filter(|a| !a.spliced) {
                if let HirKind::Var(b) = &a.expr.kind {
                    out.insert(*b);
                }
            }
        }
        _ => {}
    }
    h.for_each_child(|c| tail_call_operands(c, out));
}

/// The children of `form` that may run after its child `child`: each later
/// expression of a `begin` or a block, each later init and the body of a
/// `let`, and every other child of any other form.
fn following<'h>(form: &'h Hir, child: &Hir) -> Vec<&'h Hir> {
    let mut all = Vec::new();
    form.for_each_child(|c| all.push(c));
    let Some(at) = all.iter().position(|c| c.id == child.id) else {
        unreachable!("a form on the path holds the child below it");
    };
    match &form.kind {
        HirKind::Begin(_) | HirKind::Block { .. } | HirKind::Let { .. } => all.split_off(at + 1),
        _ => {
            all.remove(at);
            all
        }
    }
}

/// The walk that finds a function's bound operands: the bindings its tail
/// calls read whole, the forms enclosing the node it stands at, and the
/// binders it has recorded.
struct BoundWalk<'h> {
    read: FxHashSet<Binding>,
    path: Vec<&'h Hir>,
    out: FxHashMap<Binding, BoundOperand>,
}

impl<'a> Lowerer<'a> {
    /// The binders of the function body `body` that a tail call of the same
    /// function reads whole, each with what follows it.
    pub(in crate::lir::lower) fn bound_operands_of(
        &self,
        body: &Hir,
    ) -> FxHashMap<Binding, BoundOperand> {
        let mut walk = BoundWalk {
            read: FxHashSet::default(),
            path: Vec::new(),
            out: FxHashMap::default(),
        };
        tail_call_operands(body, &mut walk.read);
        if !walk.read.is_empty() {
            self.collect_bound(body, &mut walk);
        }
        walk.out
    }

    /// [`Self::bound_operands_of`] below `h`. The walk stops at a lambda, and
    /// at a loop, whose next turn runs a binder inside it again.
    fn collect_bound<'h>(&self, h: &'h Hir, walk: &mut BoundWalk<'h>) {
        match &h.kind {
            HirKind::Lambda(_) | HirKind::While { .. } | HirKind::Loop { .. } => return,
            HirKind::Define { binding, value } => self.note_bound(*binding, value, &[], h, walk),
            HirKind::Let { bindings, body } => {
                for (k, (b, init)) in bindings.iter().enumerate() {
                    let after: Vec<&Hir> = bindings[k + 1..]
                        .iter()
                        .map(|(_, i)| i)
                        .chain([&**body])
                        .collect();
                    self.note_bound(*b, init, &after, h, walk);
                }
            }
            _ => {}
        }
        walk.path.push(h);
        h.for_each_child(|c| self.collect_bound(c, walk));
        walk.path.pop();
    }

    /// Record the binder of `b` in `node`, whose init is `init`, when it
    /// qualifies. What follows it is `after` within `node`, then what follows
    /// `node` in each form of the walk's path, out to the function body.
    fn note_bound(&self, b: Binding, init: &Hir, after: &[&Hir], node: &Hir, walk: &mut BoundWalk) {
        let bi = self.arena.get(b);
        if !walk.read.contains(&b) || bi.is_mutated || bi.needs_capture() {
            return;
        }
        if !Self::has_operand_arms(init) {
            return;
        }
        let info = &self.region_info;
        let mut later = FxHashSet::default();
        for h in after {
            info.evaluation_regions_but(h, Some(b), &mut later);
        }
        let mut child = node;
        for &form in walk.path.iter().rev() {
            for sibling in following(form, child) {
                info.evaluation_regions_but(sibling, Some(b), &mut later);
            }
            child = form;
        }
        let bound = BoundOperand {
            init: init.id,
            later,
        };
        walk.out.insert(b, bound);
    }

    /// Lower `init`, the init of `binding`. Where the binding is a bound
    /// operand, each arm of the init records where it ends, under the init's
    /// HirId, for the tail call that reads the binding to claim.
    pub(in crate::lir::lower) fn lower_bound_init(
        &mut self,
        binding: Binding,
        init: &Hir,
    ) -> Result<Reg, String> {
        let bound = self
            .bound_operands
            .get(&binding)
            .is_some_and(|b| b.init == init.id);
        if !bound {
            return self.lower_expr(init);
        }
        let arms = self.operand_arm_allocations(init);
        for (&arm, elsewhere) in &arms {
            let record = TailOperandArm {
                operand: init.id,
                elsewhere: elsewhere.clone(),
            };
            self.tail_operand_arms.insert(arm, record);
        }
        let lowered = self.lower_expr(init);
        for arm in arms.keys() {
            self.tail_operand_arms.remove(arm);
        }
        lowered
    }

    /// Open a point at each recorded end of an arm of the init of the binding
    /// `operand` reads, where `operand` is a read of a bound operand. `owned`
    /// is what the call exempts through this operand alone. An end releases
    /// each of those regions that its arm's value does not name, that the init
    /// does not allocate off the arm's prefix, and that nothing after the
    /// binder reads. It postpones none.
    pub(super) fn open_bound_arm_points(
        &mut self,
        call_id: HirId,
        operand: &Hir,
        call: &TailExitHoist,
        owned: FxHashSet<Region>,
    ) {
        let HirKind::Var(b) = &operand.kind else {
            return;
        };
        let Some(bound) = self.bound_operands.get(b) else {
            return;
        };
        let init = bound.init;
        let release: FxHashSet<Region> = owned
            .into_iter()
            .filter(|r| !bound.later.contains(r))
            .collect();
        let (ends, rest): (Vec<OperandArmEnd>, Vec<OperandArmEnd>) =
            std::mem::take(&mut self.operand_arm_ends)
                .into_iter()
                .partition(|e| e.operand == init);
        self.operand_arm_ends = rest;
        for end in ends {
            let release: FxHashSet<Region> = release
                .iter()
                .copied()
                .filter(|r| !end.names.contains(r) && !end.elsewhere.contains(r))
                .collect();
            if release.is_empty() {
                continue;
            }
            let kind = PointKind::OperandArm {
                call: call_id,
                release,
                postpone: FxHashSet::default(),
            };
            let block = HoistBlock::Finished(end.block);
            let point =
                TailExitHoist::new(kind, block, end.at, call.loaded(), FxHashSet::default());
            self.tail_exit_hoist.push(point);
        }
    }
}
