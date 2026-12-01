// audited: 2026-11-30
//! What one activation owes the region system when it ends.
//!
//! Two obligations, one life. The **owner node** is the pages-less forest root
//! `AdoptIntoActivation` adopts members into; the **deferred set** is the
//! releases a frame-replacing tail call stranded, which the new activation took
//! over. Both must reach the activation's normal completion across however many
//! parks it takes on the way, and both must be discharged where the activation
//! is abandoned instead (docs/impl/region/owner.md).
//!
//! Carrying them as one record is what makes the move discipline enforceable:
//! every site that takes the slot, parks it in a `BytecodeFrame`, restores it,
//! or releases it handles both or neither. Split into two carriers, a park that
//! moved one and dropped the other would be a leak on one side and a strand on
//! the other, and nothing would fail on it.

use crate::hir::region::RuntimeRegion;

/// The region obligations of one activation, held in `Fiber::activation_dues`
/// (one entry per activation frame, parallel to `activation_region_maps`) and
/// MOVED into `BytecodeFrame::activation_dues` for the duration of a park.
///
/// Not `Clone`, and neither are the frames that carry it: a clone would
/// duplicate obligations, two records naming one region releasing it twice.
/// Every hand-off of a parked chain moves it.
#[derive(Debug, Default)]
pub struct ActivationDues {
    /// The activation's owner node — the forest root minted lazily on the first
    /// `AdoptIntoActivation`, whose single decref subtree-drops every member the
    /// activation adopted. `None` for an activation that never adopted.
    pub owner_node: Option<RuntimeRegion>,
    /// The per-call regions this activation took over from frame-replacing tail
    /// calls: the callee closure's own region, and the merged closure-cycle
    /// arena a letrec body tail-called out of. Each entry is owed one decref,
    /// and a region has one entry; [`Self::defer`] hands a repeat back.
    pub deferred: Vec<RuntimeRegion>,
}

impl ActivationDues {
    /// The dues of an activation that adopted `node` and deferred nothing — the
    /// shape a test builds a park from directly, where the production sites take
    /// the whole record off the live slot.
    pub fn with_owner_node(node: RuntimeRegion) -> Self {
        ActivationDues {
            owner_node: Some(node),
            deferred: Vec::new(),
        }
    }

    /// The dues of an activation that opens owing nothing, whose deferred set
    /// fills `spare`, an empty list a call gave back (docs/impl/spares.md).
    pub fn owing_nothing(spare: Vec<RuntimeRegion>) -> Self {
        debug_assert!(spare.is_empty(), "a spare deferred list is empty");
        ActivationDues {
            owner_node: None,
            deferred: spare,
        }
    }

    /// Whether this activation owes nothing at all.
    pub fn is_empty(&self) -> bool {
        self.owner_node.is_none() && self.deferred.is_empty()
    }

    /// Take over one stranded release, and answer the surplus: `region` itself
    /// where the record already owes it. Each deferral is a reference of its
    /// own, and the entry already owed holds the region until the activation
    /// ends, so the caller releases the surplus now. Called where the tail call
    /// is BUILT (`tail_call_inner`), so the deferral is recorded on the
    /// activation that owes it whether or not the interpreter trampoline is the
    /// loop that consumes the pending call.
    #[must_use = "a repeated deferral is a reference the caller must release"]
    pub fn defer(&mut self, region: RuntimeRegion) -> Option<RuntimeRegion> {
        if self.deferred.contains(&region) {
            return Some(region);
        }
        self.deferred.push(region);
        None
    }

    /// Take the deferred set alone, leaving the node in place. The abandoned
    /// exits run these where the clean break would have; the node's own
    /// disposal there is a separate question (it rides out to the caller that
    /// may still park the frame).
    pub fn take_deferred(&mut self) -> Vec<RuntimeRegion> {
        std::mem::take(&mut self.deferred)
    }
}

#[cfg(test)]
mod tests;
