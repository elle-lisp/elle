// audited: 2026-12-01
//! What each graft bound to a parameter of a function this unit defines, which inference joins as a call site.
//!
//! docs/impl/graft.md
//! docs/impl/typeinfer.md
//! docs/impl/typeinfer/peel.md

use crate::hir::binding::Binding;
use crate::hir::expr::HirId;
use crate::hir::types::{TyId, TypeInterner};
use rustc_hash::FxHashMap;

/// The operand one graft bound to one parameter of a function this unit
/// defines. The definition stays, and its parameter takes its type from what
/// its calls pass; a grafted call is no longer in the tree to say so.
#[derive(Debug, Clone)]
pub(crate) struct Contribution {
    /// The function binding whose call was grafted.
    pub(crate) function: Binding,
    /// That function's parameter.
    pub(crate) param: Binding,
    pub(crate) operand: Operand,
}

impl Contribution {
    pub(crate) fn new(function: Binding, param: Binding, operand: Operand) -> Self {
        Contribution {
            function,
            param,
            operand,
        }
    }
}

/// Where inference reads the type a grafted operand had.
#[derive(Debug, Clone)]
pub(crate) enum Operand {
    /// An immediate literal, or the list shape a rest parameter received.
    Type(TyId),
    /// A local the graft bound with a `let`: its type is its initializer's,
    /// read where the `let` sits.
    Local(Binding),
    /// The caller's own binding, written in the body in place of the
    /// parameter. Each occurrence's type is read where it stands, so a guard
    /// around the call site narrows what it contributes. With no occurrence
    /// left, the binding's own type answers.
    Occurrences(Vec<HirId>, Binding),
}

/// Every contribution the graft made, for inference to join.
#[derive(Debug, Default)]
pub(crate) struct GraftRecord {
    contributions: Vec<Contribution>,
}

impl GraftRecord {
    pub(crate) fn push(&mut self, c: Contribution) {
        self.contributions.push(c);
    }

    pub(crate) fn contributions(&self) -> &[Contribution] {
        &self.contributions
    }

    /// Every node id an `Occurrences` operand names, for a pass that rebuilds
    /// those nodes to report where they went.
    pub(crate) fn tracked_nodes(&self) -> impl Iterator<Item = HirId> + '_ {
        self.contributions
            .iter()
            .filter_map(|c| match &c.operand {
                Operand::Occurrences(ids, _) => Some(ids.iter().copied()),
                _ => None,
            })
            .flatten()
    }

    /// Follow a rebuild: each tracked id becomes the ids of the nodes rebuilt
    /// from it, several when the rebuild duplicated its subtree.
    pub(crate) fn remap(&mut self, moved: &FxHashMap<HirId, Vec<HirId>>) {
        for c in &mut self.contributions {
            if let Operand::Occurrences(ids, _) = &mut c.operand {
                *ids = ids
                    .iter()
                    .flat_map(|id| moved.get(id).cloned().unwrap_or_else(|| vec![*id]))
                    .collect();
            }
        }
    }

    /// Follow a copy of a subtree, which passes what the original passes. Each
    /// tracked id in `ids` also names its copy, and each `Local` operand the
    /// copy rebinds in `bindings` contributes again under the copy's binding.
    /// Answers the index each new contribution copies, in the order pushed.
    pub(crate) fn follow_copy(
        &mut self,
        ids: &FxHashMap<HirId, HirId>,
        bindings: &FxHashMap<Binding, Binding>,
    ) -> Vec<usize> {
        let moved = self
            .tracked_nodes()
            .filter_map(|id| ids.get(&id).map(|copy| (id, vec![id, *copy])))
            .collect();
        self.remap(&moved);
        let mut copied = Vec::new();
        for i in 0..self.contributions.len() {
            let c = &self.contributions[i];
            if let Operand::Local(b) = c.operand {
                if let Some(copy) = bindings.get(&b) {
                    let next = Contribution::new(c.function, c.param, Operand::Local(*copy));
                    self.contributions.push(next);
                    copied.push(i);
                }
            }
        }
        copied
    }
}

/// The type each contribution read, in the record's order. A round of
/// inference meets each reading with the one the round before it settled on,
/// so no fold widens a contribution.
#[derive(Debug, Clone)]
pub(crate) struct Readings(Vec<TyId>);

impl Readings {
    /// Top for every contribution: what the first round meets with.
    pub(crate) fn unread(record: &GraftRecord) -> Self {
        Readings(vec![TypeInterner::TOP; record.contributions.len()])
    }

    /// What contribution `i` read.
    pub(crate) fn get(&self, i: usize) -> TyId {
        self.0[i]
    }

    pub(crate) fn set(&mut self, i: usize, ty: TyId) {
        self.0[i] = ty;
    }

    /// Follow `GraftRecord::follow_copy`: each new contribution starts from
    /// the reading of the one it copies, which holds of every value the copy
    /// passes.
    pub(crate) fn follow(&mut self, copied: &[usize]) {
        for &i in copied {
            self.0.push(self.0[i]);
        }
    }
}
