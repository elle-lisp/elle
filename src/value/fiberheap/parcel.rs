// audited: 2026-12-20
//! The heap's side of a parcel: a carried value's reserved slot, and a sealed region detached and attached.
//!
//! docs/impl/send/parcel.md
//! docs/impl/send/walk.md
//! docs/impl/send/detach.md
//!
//! The region store moves the pages; these wrappers move the heap's object
//! count with them. A detached region's objects leave the count, an attached
//! one's join it, and a filled slot is one object more.

use crate::hir::region::RuntimeRegion;
use crate::value::heap::HeapObject;
use crate::value::Value;

use super::regionpool::Detached;
use super::FiberHeap;

/// The address of a slot inside a sealed region's pages: an object slot the
/// walk reserved, or a `Value` field the attach writes. A type of its own, so
/// no other address stands in for one (docs/impl/send/parcel.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct SlotAddr(usize);

impl SlotAddr {
    /// The slot at `addr`.
    pub(crate) fn at(addr: usize) -> SlotAddr {
        SlotAddr(addr)
    }

    /// The slot's address.
    pub(crate) fn addr(self) -> usize {
        self.0
    }
}

impl FiberHeap {
    /// Reserve a zeroed object slot in `region` for a carried value. The slot
    /// is counted and listed nowhere until [`Self::fill_slot`] writes it.
    pub(crate) fn reserve_slot(&mut self, region: RuntimeRegion) -> SlotAddr {
        SlotAddr(self.region_store.reserve_slot(region) as usize)
    }

    /// Write `obj` into the reserved `slot` of `region`, count its references
    /// and the object, and answer the value that names it.
    ///
    /// # Safety
    /// `slot` is a slot `region`'s pages hold, reserved and not yet filled.
    pub(crate) unsafe fn fill_slot(
        &mut self,
        region: RuntimeRegion,
        slot: SlotAddr,
        obj: HeapObject,
    ) -> Value {
        let tag = obj.value_tag();
        let ptr = slot.0 as *mut HeapObject;
        self.region_store.fill_slot(region, ptr, obj);
        self.note_mints(1);
        Value::from_heap_ptr(ptr as *const (), tag)
    }

    /// Write `value` into the `Value` field at `slot` of `region`, and count
    /// the reference it makes from `region`, as hydration does for a
    /// reconstructed field (docs/impl/image/hydration.md).
    ///
    /// # Safety
    /// `slot` is a `Value` field inside an object of `region`, and holds no
    /// reference yet.
    pub(crate) unsafe fn fill_field(
        &mut self,
        region: RuntimeRegion,
        slot: SlotAddr,
        value: Value,
    ) {
        *(slot.0 as *mut Value) = value;
        let target = value
            .as_heap_ptr()
            .and_then(|p| RuntimeRegion::new(self.region_of_ptr(p)));
        if let Some(target) = target {
            self.incref_region(target);
            self.record_outgoing_edge(Some(region), Some(target));
        }
    }

    /// Whether the caller's reference is the only one `region` has, and no
    /// other region holds it (docs/impl/send/detach.md).
    pub(crate) fn region_held_alone(&self, region: RuntimeRegion) -> bool {
        self.region_store.held_alone(region)
    }

    /// How many outgoing edges `region` holds to this heap's root region, where
    /// the default traitsets live, or `None` where one ends anywhere else.
    pub(crate) fn region_traits_edges(&self, region: RuntimeRegion) -> Option<u32> {
        self.region_store
            .edges_only_to(region, self.root_region_slot())
    }

    /// Give back one edge from `region` to this heap's root region, and the
    /// reference it counted: a `traits` field a detach cleared.
    pub(crate) fn release_traits_edge(&mut self, region: RuntimeRegion) {
        if let Some(home) = self.root_region_slot() {
            self.unrecord_outgoing_edge(Some(region), Some(home));
            self.decref_region(home);
        }
    }

    /// Detach the sealed region `region` from this heap. Its objects leave the
    /// heap's count.
    pub(crate) fn detach_region(&mut self, region: RuntimeRegion) -> Detached {
        let detached = self.region_store.detach_region(region);
        self.alloc_count -= detached.obj_count();
        detached
    }

    /// Attach a detached region to this heap, at one reference, the caller's.
    /// Its objects join the heap's count.
    pub(crate) fn attach_region(&mut self, detached: Detached) -> RuntimeRegion {
        let objects = detached.obj_count();
        let region = self.region_store.attach_region(detached);
        self.note_mints(objects);
        region
    }
}
