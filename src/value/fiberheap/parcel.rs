// audited: 2026-11-29
//! The heap's side of a parcel: a carried value's reserved slot, and a sealed region detached and attached.
//!
//! docs/impl/send/parcel.md
//! docs/impl/send/walk.md

use crate::hir::region::RuntimeRegion;

use super::FiberHeap;

impl FiberHeap {
    /// Detach the sealed region `region` from this heap.
    pub(crate) fn detach_region(&mut self, _region: RuntimeRegion) {
        unimplemented!("no region detaches yet")
    }
}
