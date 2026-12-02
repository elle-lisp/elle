// audited: 2026-12-01
//! The relocation points that say which paths a release still has to cover.
//! A frame-replacing tail call opens one, as do a `break` and each arm of a
//! branch operand; a branch merge and a block's exit label inherit them.
//!
//! docs/impl/region/relocate.md
//! docs/impl/region/replicate.md
//! docs/impl/region/breakpoint.md

use super::*;

mod armpoint;
mod arms;
mod breakpoint;
mod moved;
pub(crate) use armpoint::{BoundOperand, OperandArmEnd, PointKind, TailOperandArm};
pub(crate) use moved::TailMoves;

/// A position some path leaves the release stream at, into which a release
/// emitted later may be MOVED or REPLICATED.
///
/// Three openers, which [`PointKind`] names. A frame-replacing tail call opens
/// one in its own block, and a `break` one at the end of the block it leaves.
/// The tail call also opens one at the end of each arm of a branch operand. A
/// branch merge inherits the points of the arms that reach it and the points that
/// already covered the branch's entry, so a point outlives its own block. A
/// block's exit label inherits the points that cover its breaks.
///
/// docs/impl/region/replicate.md
/// docs/impl/region/breakpoint.md
#[derive(Clone)]
pub(crate) struct TailExitHoist {
    /// Where in the block's instruction list a replica is spliced. That is the
    /// index of the `TailCall` for a call's point. For a break's or an operand
    /// arm's, it is the end of the list, whose jump is the block's terminator.
    /// Each splice advances the index past
    /// what it inserted, so successive replicas keep their emission order.
    pub(super) at: usize,
    /// The block the point sits in.
    pub(super) block: HoistBlock,
    /// The local slots and capture indices the call's operands were loaded
    /// from, read off the emitted instructions rather than the HIR. A release
    /// that reloads one of these IS the ownership move, however ANF spelled the
    /// argument.
    pub(super) operand_locals: rustc_hash::FxHashSet<u16>,
    pub(super) operand_captures: rustc_hash::FxHashSet<u16>,
    /// Regions whose release must STAY where the lowerer put it, canonicalized
    /// through the merge forest: those the callee or an argument subtree names,
    /// and for a break's point those the value it carries names. An operand
    /// arm's point leaves it empty, and its [`PointKind`] says what it admits.
    pub(super) exempt: rustc_hash::FxHashSet<crate::hir::region::Region>,
    /// What opened the point, which decides its lifetime and what it admits.
    pub(super) kind: PointKind,
    /// The labeled block a `break` this point covers jumps to. The point then
    /// lives while that block is open, and the block's exit label inherits it.
    pub(super) carried: Option<BlockId>,
}

/// The local slots and capture indices a point's operands were loaded from,
/// read off the emitted instructions.
#[derive(Clone, Default)]
pub(crate) struct LoadedFrom {
    pub(super) locals: rustc_hash::FxHashSet<u16>,
    pub(super) captures: rustc_hash::FxHashSet<u16>,
}

impl TailExitHoist {
    /// A point that `kind` opened at index `at` of `block`, whose operands
    /// were `loaded` and whose release of each region in `exempt` stays put.
    pub(in crate::lir::lower) fn new(
        kind: PointKind,
        block: HoistBlock,
        at: usize,
        loaded: LoadedFrom,
        exempt: rustc_hash::FxHashSet<crate::hir::region::Region>,
    ) -> Self {
        TailExitHoist {
            at,
            block,
            operand_locals: loaded.locals,
            operand_captures: loaded.captures,
            exempt,
            kind,
            carried: None,
        }
    }

    /// What this point's operands were loaded from.
    pub(in crate::lir::lower) fn loaded(&self) -> LoadedFrom {
        LoadedFrom {
            locals: self.operand_locals.clone(),
            captures: self.operand_captures.clone(),
        }
    }
}

/// What a branch lowering holds across its arms, so `open_branch_merge` can
/// hand the merge block everything that covers it. Two sources, collected at
/// different moments because they are sealed differently.
///
/// docs/impl/region/replicate.md
pub(crate) struct BranchHoists {
    /// The enclosing branch's `arm_exit_hoists`, restored at the merge so a
    /// nested branch's arms never leak into it.
    pub(super) saved: Vec<TailExitHoist>,
    /// The points that already covered the position the branch was entered at.
    pub(super) inherited: Vec<TailExitHoist>,
}

/// Where a relocation point lives, and with it which of the two placements
/// applies: a MOVE within the block still being filled, or a REPLICA spliced
/// into an arm that has already closed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum HoistBlock {
    /// The block the lowerer is filling. Its label validates the point — a
    /// stale one names an instruction list this block no longer is.
    Current(Label),
    /// A branch arm the builder has already finished, by index. Blocks are only
    /// ever appended, so the index stays valid for the function's life.
    Finished(usize),
}

impl<'a> Lowerer<'a> {
    /// Start collecting the relocation points of a branch's arms. The answer is
    /// what [`Self::open_branch_merge`] needs to hand the merge block: the
    /// enclosing branch's collection to restore, and the points already covering
    /// the branch's entry.
    ///
    /// Each branch lowering brackets its arms with this pair — `if`, `cond`,
    /// `match`, and the branch `and`/`or` compile to. A branch nested inside an
    /// arm collects into its own list and hands its union up.
    ///
    /// Only the [`super::HoistBlock::Finished`] points are inherited: one still
    /// naming the open block has no closed instruction list to be spliced into.
    /// They are MOVED out rather than copied, a point being mutable state that
    /// two records of would diverge. An operand arm point whose call's point
    /// names the open block stays behind with it, and dies with it.
    ///
    /// docs/impl/region/replicate.md
    pub(super) fn begin_branch_arms(&mut self) -> super::BranchHoists {
        let staying: Vec<HirId> = self
            .tail_exit_hoist
            .iter()
            .filter(|h| matches!(h.block, super::HoistBlock::Current(_)))
            .filter_map(|h| h.call())
            .collect();
        let mut inherited = Vec::new();
        self.tail_exit_hoist.retain(|h| {
            let moves = matches!(h.block, super::HoistBlock::Finished(_))
                && h.arm_of().is_none_or(|call| !staying.contains(&call));
            if moves {
                inherited.push(h.clone());
            }
            !moves
        });
        super::BranchHoists {
            saved: std::mem::take(&mut self.arm_exit_hoists),
            inherited,
        }
    }

    /// Seal the relocation points of the arm-final block into the branch's
    /// collection. Called immediately before the arm's `finish_block`, while the
    /// block index that call is about to assign is still predictable.
    ///
    /// Rebasing here is what keeps every sealed point addressable: `blocks` is
    /// only ever appended to, so the index this arm is about to take stays valid
    /// for the rest of the function. A point naming some *other* block cannot be
    /// spliced into from here and is dropped rather than carried stale.
    pub(super) fn seal_arm_hoists(&mut self) {
        let index = self.built().finished_len();
        let label = self.built().open_label();
        let sealed = self
            .tail_exit_hoist
            .drain(..)
            .filter_map(|mut h| match h.block {
                super::HoistBlock::Current(l) if l == label => {
                    h.block = super::HoistBlock::Finished(index);
                    Some(h)
                }
                super::HoistBlock::Current(_) => None,
                super::HoistBlock::Finished(_) => Some(h),
            });
        self.arm_exit_hoists.extend(sealed);
    }

    /// Hand the merge block just opened the points its arms sealed and the
    /// points that covered the branch's entry, and restore the enclosing
    /// branch's collection. The two sets cannot double-count each other. The
    /// break scope filter is asked here too, the merge being a position past
    /// the branch.
    ///
    /// docs/impl/region/replicate.md
    pub(super) fn open_branch_merge(&mut self, hoists: super::BranchHoists) {
        let super::BranchHoists { saved, inherited } = hoists;
        self.tail_exit_hoist = std::mem::replace(&mut self.arm_exit_hoists, saved);
        self.tail_exit_hoist.extend(inherited);
        self.retain_open_break_points();
    }

    /// Open the relocation point a frame-replacing tail call leaves behind. The
    /// `TailCall` was just emitted as the last instruction of the open block,
    /// so every release the lowerer emits after it runs on the native
    /// fall-through alone.
    ///
    /// `exempt` is read off the call itself: the regions the callee, the VALUE
    /// of an argument that takes the move, the call's result placeholder, or a
    /// deferred channel name. `moves` holds what the operands were loaded from
    /// and the argument half ([`TailMoves`]). The call then opens the points of
    /// its operands' arms ([`Self::open_operand_arm_points`]).
    ///
    /// docs/impl/region/relocate.md
    /// docs/impl/region/operand.md
    pub(super) fn open_tail_exit_hoist(
        &mut self,
        call_id: HirId,
        func: &Hir,
        args: &[crate::hir::CallArg],
        moves: TailMoves,
    ) {
        let TailMoves { loaded, regions } = moves;
        let mut exempt = rustc_hash::FxHashSet::default();
        if let Some(&r) = self.region_info.alloc_region.get(&call_id) {
            exempt.insert(self.region_info.merged_root(r));
        }
        // The merged arenas a letrec body's tail call hands to the runtime's
        // deferred release: that channel supplies each release, so hoisting one
        // here would make both fire (docs/impl/region/cycletail.md).
        for &root in self
            .region_info
            .cycle_tail_release
            .get(&call_id)
            .into_iter()
            .flatten()
        {
            exempt.insert(self.region_info.merged_root(root));
        }
        self.region_info.operand_value_regions(func, &mut exempt);
        let fixed = exempt.clone();
        // The argument half is reconsidered per region before it joins `exempt`,
        // so a region the CALLEE or the call's own result already exempts keeps
        // that exemption whatever an argument names.
        exempt.extend(regions);
        // This call dominates every position after it in the block, so it alone
        // covers them and every earlier point is dropped, save a break's. The
        // break's path left the block before this call, so the call dominates
        // none of it (docs/impl/region/breakpoint.md).
        let breaks: Vec<_> = std::mem::take(&mut self.tail_exit_hoist)
            .into_iter()
            .filter(|h| h.bound_block().is_some())
            .collect();
        let kind = PointKind::TailCall {
            call: call_id,
            postponed: rustc_hash::FxHashMap::default(),
        };
        let block = super::HoistBlock::Current(self.built().open_label());
        let at = self.built().open_len() - 1;
        let point = super::TailExitHoist::new(kind, block, at, loaded, exempt);
        self.tail_exit_hoist.push(point);
        self.open_operand_arm_points(call_id, func, args, &fixed);
        self.tail_exit_hoist.extend(breaks);
    }
}
