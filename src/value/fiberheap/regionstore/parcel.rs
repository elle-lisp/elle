// audited: 2026-12-20
//! A sealed region leaves the store whole, into a parcel, and a parcel's pages join a store as a region.
//!
//! docs/impl/send/parcel.md
//! docs/impl/send/detach.md
//!
//! A detach is neither a free nor a leak, and an attach is no mint, so each
//! has a counter of its own. Neither returns a page to the page pool.

use super::super::regionpool::Detached;
use super::*;
use crate::value::heap::HeapObject;

impl RegionStore {
    /// Claim a zeroed object slot in `id`, listed and counted nowhere, for a
    /// carried value the attach builds (docs/impl/send/walk.md).
    pub(crate) fn reserve_slot(&mut self, id: RuntimeRegion) -> *mut HeapObject {
        self.ensure(id);
        let entry = self.regions[id.get() as usize]
            .as_mut()
            .expect("ensure created the entry");
        entry.pool.reserve_slot(&mut self.pool)
    }

    /// Write `obj` into the reserved slot `slot` of `id`, and count its
    /// cross-region references as the alloc funnel does.
    ///
    /// # Safety
    /// `slot` is a slot `id`'s pages hold, reserved and not yet filled.
    pub(crate) unsafe fn fill_slot(
        &mut self,
        id: RuntimeRegion,
        slot: *mut HeapObject,
        obj: HeapObject,
    ) {
        self.incref_cross_region_refs(&obj, id.get());
        let entry = self.regions[id.get() as usize]
            .as_mut()
            .expect("a filled slot's region is live");
        entry.pool.fill_slot(slot, obj);
    }

    /// Whether `id` is counted at one reference, the caller's, is a member of
    /// no ownership forest, has no incoming edge and is no hydrated image: the
    /// checks [`Self::detach_region`] makes before it reads a region's objects
    /// (docs/impl/send/detach.md).
    pub(crate) fn held_alone(&self, id: RuntimeRegion) -> bool {
        self.regions
            .get(id.get() as usize)
            .and_then(Option::as_ref)
            .is_some_and(|entry| {
                matches!(entry.reclaim, Reclaim::Counted(1))
                    && entry.owned_children.is_empty()
                    && entry.incoming.is_empty()
                    && !entry.pool.is_image()
            })
    }

    /// How many outgoing edges `id` holds to `home`, or `None` where one ends
    /// anywhere else: the edges a region holds to the default traitsets its
    /// objects name, and no other.
    pub(crate) fn edges_only_to(
        &self,
        id: RuntimeRegion,
        home: Option<RuntimeRegion>,
    ) -> Option<u32> {
        let entry = self
            .regions
            .get(id.get() as usize)
            .and_then(Option::as_ref)?;
        let mut count = 0;
        for (&far, &n) in &entry.outgoing {
            if Some(far) != home {
                return None;
            }
            count += n;
        }
        Some(count)
    }

    /// Move the sealed region `id` out of this store, after checking what
    /// sealing promised (docs/impl/send/parcel.md). The id's generation moves
    /// and the id returns to the free list, as a free's does. No page goes to
    /// the page pool, and no destructor runs.
    pub(crate) fn detach_region(&mut self, id: RuntimeRegion) -> Detached {
        let idx = id.get() as usize;
        let entry = self
            .regions
            .get(idx)
            .and_then(Option::as_ref)
            .unwrap_or_else(|| panic!("detach: region {id} has no entry"));
        assert!(
            matches!(entry.reclaim, Reclaim::Counted(1)),
            "detach: region {id} is not counted at one reference, the caller's"
        );
        assert!(
            entry.owned_children.is_empty(),
            "detach: region {id} owns {} regions of the ownership forest",
            entry.owned_children.len()
        );
        if let Some(far) = entry.outgoing.keys().next() {
            panic!(
                "detach: region {id} holds an outgoing edge to region {far}, so it is not sealed"
            );
        }
        if let Some(near) = entry.incoming.keys().next() {
            panic!("detach: region {id} holds an incoming edge from region {near}, so it is not sealed");
        }
        assert!(
            !entry.pool.is_image(),
            "detach: region {id} is a hydrated image, whose pages belong to its mapping"
        );
        if let Some(tag) = entry.pool.owner_outside_pages() {
            panic!("detach: region {id} lists a {tag:?}, which owns memory outside its pages");
        }
        let mut entry = self.regions[idx].take().expect("checked above");
        let detached = entry.pool.hand_over();
        self.bump_generation(id.get());
        self.free_physical.push(id.get());
        self.keep_entry(entry);
        self.counters.count_detach();
        detached
    }

    /// Mint a counted region over a parcel's pages, at one reference, the
    /// caller's. Each page takes this region's header.
    pub(crate) fn attach_region(&mut self, detached: Detached) -> RuntimeRegion {
        let id = self.new_runtime_region();
        self.ensure(id);
        let floor = self.pool.initial_page_size();
        self.regions[id.get() as usize]
            .as_mut()
            .expect("ensure created the entry")
            .pool
            .take_over(detached, floor);
        self.counters.count_attach();
        id
    }
}
