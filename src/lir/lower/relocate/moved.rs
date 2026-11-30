// audited: 2026-11-29
//! What a tail call's operands hand the callee, read once for the callee deferral and the relocation point.
//!
//! docs/impl/region/relocate.md

use super::super::*;
use super::LoadedFrom;
use crate::hir::region::Region;
use rustc_hash::FxHashSet;

/// What a tail call's operands hand the callee: the local slots and capture
/// indices they were loaded from, and the regions its arguments move.
///
/// Two readers take one value. The call's relocation point keeps each moved
/// region's release where the lowerer put it, since that release is the
/// reference the callee's owned-param release takes over. The callee deferral
/// refuses a dying callee region an argument moves, since that reference is
/// already spent.
pub(crate) struct TailMoves {
    pub(super) loaded: LoadedFrom,
    pub(super) regions: FxHashSet<Region>,
}

impl TailMoves {
    /// Whether a moved argument carries `root`, a root of the merge forest.
    pub(in crate::lir::lower) fn carries(&self, root: Region) -> bool {
        self.regions.contains(&root)
    }
}

impl<'a> Lowerer<'a> {
    /// What the tail call whose operands sit in `operands` hands its callee.
    /// An argument in `retained` moves none of the frame's references.
    pub(in crate::lir::lower) fn tail_call_moves(
        &self,
        args: &[crate::hir::CallArg],
        operands: &[Reg],
        retained: &FxHashSet<HirId>,
    ) -> TailMoves {
        // Which slots the operands now on the stack came from, read off the
        // emitted instructions rather than the HIR. ANF may have bound an operand
        // to a synthetic binding whose region the syntax walk does not connect
        // back to this call. The load that put it on the stack is right here
        // either way.
        let loaded = self.loaded_from(|r| operands.contains(&r));
        let regions = self.regions_moved_by(args, &loaded, retained);
        TailMoves { loaded, regions }
    }

    /// The regions a tail call's arguments hand the callee by the move,
    /// canonicalized through the merge forest. The release the frame strands
    /// for each is the reference the callee's owned-param release takes over.
    /// A destructured leaf moves a region only where the call passes the slot
    /// that region's release loads (`loaded`).
    fn regions_moved_by(
        &self,
        args: &[crate::hir::CallArg],
        loaded: &LoadedFrom,
        retained: &FxHashSet<HirId>,
    ) -> FxHashSet<Region> {
        let moved: Vec<&crate::hir::CallArg> = args
            .iter()
            .filter(|a| !retained.contains(&a.expr.id))
            .collect();
        let mut regions = FxHashSet::default();
        for a in &moved {
            self.region_info
                .operand_value_regions(&a.expr, &mut regions);
        }
        for a in &moved {
            self.drop_leaf_only_exemptions(&a.expr, loaded, &mut regions);
        }
        regions
    }

    /// The local slots and capture indices the open block's loads into
    /// registers `wanted` selects read from — what an operand now on the stack
    /// was loaded from, read off the emitted instructions.
    pub(super) fn loaded_from(&self, wanted: impl Fn(Reg) -> bool) -> LoadedFrom {
        let mut loaded = LoadedFrom::default();
        for i in self.built().open_instrs(0) {
            match i {
                InstrRef::LoadLocal { dst, slot } if wanted(dst) => {
                    loaded.locals.insert(slot);
                }
                InstrRef::LoadCapture { dst, index } | InstrRef::LoadCaptureRaw { dst, index }
                    if wanted(dst) =>
                {
                    loaded.captures.insert(index);
                }
                _ => {}
            }
        }
        loaded
    }

    /// Take back the exemption of a region a destructured leaf argument only
    /// NAMES, one region at a time.
    ///
    /// Every other binding that names a region names the whole value. A region
    /// a leaf's rest name HOLDS keeps its exemption outright. Each remaining one
    /// keeps it where the call passes the very slot that region's release route
    /// loads. A region with no recorded slot releases by id and keeps it too,
    /// there being no slot to compare.
    ///
    /// docs/impl/region/relocate.md
    fn drop_leaf_only_exemptions(
        &self,
        h: &Hir,
        loaded: &LoadedFrom,
        exempt: &mut FxHashSet<Region>,
    ) {
        let HirKind::Var(b) = &h.kind else { return };
        if !self.region_info.destructure_leaf_bindings.contains(b) {
            return;
        }
        for &r in self
            .region_info
            .binding_source_regions
            .get(b)
            .into_iter()
            .flatten()
        {
            let root = self.region_info.merged_root(r);
            if self.region_info.names_built_rest_collection(*b, root) {
                continue;
            }
            let moved = match self.region_to_slot.get(&root) {
                Some(ValueSlot::Local(s)) => loaded.locals.contains(s),
                Some(ValueSlot::Env(i)) => loaded.captures.contains(i),
                None => true,
            };
            if !moved {
                exempt.remove(&root);
            }
        }
    }
}
