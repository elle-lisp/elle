// audited: 2026-12-03
//! A region pool's parcel side: the slot reserved for a carried value, and a sealed region's pages handed over and taken.
//!
//! docs/impl/send/parcel.md
//! docs/impl/send/walk.md
//!
//! Only the region store builds a `Detached`, and only the region store takes
//! one apart. A page keeps its address and its cursors across the move, and
//! the taking pool stamps it as its own.

use std::mem::{size_of, take};

use super::super::owns_outside_pages;
use super::{header, PagePool, PageStamp, RegionPage, RegionPool};
use crate::value::heap::{HeapObject, HeapTag};

/// A sealed region's pages with their cursors, its two object lists and its
/// object count, between two stores (docs/impl/send/parcel.md).
pub(crate) struct Detached {
    pages: Vec<RegionPage>,
    dtors: Vec<*mut HeapObject>,
    ref_objs: Vec<*mut HeapObject>,
    obj_count: usize,
}

// SAFETY: a `Detached` owns every page it names, and no store indexes them.
// Each listed pointer points into those pages, and the detach has checked that
// no listed object owns memory outside them.
unsafe impl Send for Detached {}

impl Detached {
    /// The objects the region's lists count.
    pub(crate) fn obj_count(&self) -> usize {
        self.obj_count
    }
}

impl RegionPage {
    /// Write this page's header for `region_id` at `stamp`, keeping its
    /// cursors. A claimed page, a hydrated one and an attached one all take
    /// their header here.
    pub(super) fn stamp_for(&mut self, region_id: u32, stamp: PageStamp) {
        let len = self.page.len();
        // SAFETY: the page is a writable mapping of `len` bytes, a power of two.
        unsafe { header::write(self.page.as_mut_ptr(), region_id, stamp, len) };
    }
}

impl RegionPool {
    /// Claim one object slot, write it zero, and answer it. The slot is listed
    /// on neither object list and counted nowhere, so no scan reads it until a
    /// [`fill_slot`](Self::fill_slot) writes it (docs/impl/send/walk.md).
    pub(crate) fn reserve_slot(&mut self, pool: &mut PagePool) -> *mut HeapObject {
        let ptr = match self.pages.last_mut().and_then(RegionPage::try_alloc_obj) {
            Some(ptr) => ptr,
            None => {
                self.add_page(pool);
                self.pages
                    .last_mut()
                    .and_then(RegionPage::try_alloc_obj)
                    .expect("fresh page too small for HeapObject")
            }
        };
        // SAFETY: the slot is `size_of::<HeapObject>()` bytes of this region's
        // page, claimed above and seen by nothing else.
        unsafe { std::ptr::write_bytes(ptr as *mut u8, 0, size_of::<HeapObject>()) };
        ptr
    }

    /// Write `obj` into the reserved slot `slot`, then list and count it as
    /// the alloc path does an object of its own.
    ///
    /// # Safety
    /// `slot` is a slot this pool's pages hold, reserved and not yet filled.
    pub(crate) unsafe fn fill_slot(&mut self, slot: *mut HeapObject, obj: HeapObject) {
        let tag = obj.tag();
        std::ptr::write(slot, obj);
        self.list(slot, tag);
        self.obj_count += 1;
    }

    /// Enter one object on the list its tag routes it to: the destructor list,
    /// the reference list, or neither.
    pub(super) fn list(&mut self, ptr: *mut HeapObject, tag: HeapTag) {
        if super::needs_drop(tag) {
            self.dtors.push(ptr);
        } else if super::holds_value_refs(tag) {
            self.ref_objs.push(ptr);
        }
    }

    /// The tag of the first listed object that owns memory outside the pages,
    /// if any. A detach refuses a region that answers one.
    pub(crate) fn owner_outside_pages(&self) -> Option<HeapTag> {
        self.live_objects()
            .map(HeapObject::tag)
            .find(|&tag| owns_outside_pages(tag))
    }

    /// Whether this region's pages are a hydrated image's mapping.
    pub(crate) fn is_image(&self) -> bool {
        self.image.is_some()
    }

    /// Hand every page, both lists and the count over, leaving this pool
    /// empty for the region it serves next.
    pub(crate) fn hand_over(&mut self) -> Detached {
        debug_assert!(self.image.is_none(), "a hydrated image never detaches");
        self.bases.clear();
        Detached {
            pages: take(&mut self.pages),
            dtors: take(&mut self.dtors),
            ref_objs: take(&mut self.ref_objs),
            obj_count: take(&mut self.obj_count),
        }
    }

    /// Take a detached region's pages, lists and count into this empty pool,
    /// stamping each page as this region's. Every page is at least `floor`
    /// bytes, the size the header walk starts from.
    pub(crate) fn take_over(&mut self, detached: Detached, floor: usize) {
        debug_assert!(
            self.pages.is_empty() && self.obj_count == 0 && self.image.is_none(),
            "a parcel attaches into a fresh pool"
        );
        for mut page in detached.pages {
            assert!(
                page.page.len() >= floor,
                "attach: a {}-byte page is below this store's {floor}-byte page floor, \
                 so no pointer into it would resolve",
                page.page.len(),
            );
            page.stamp_for(self.region_id, self.stamp);
            self.bases.insert(page.page.as_ptr() as usize);
            self.pages.push(page);
        }
        self.dtors = detached.dtors;
        self.ref_objs = detached.ref_objs;
        self.obj_count = detached.obj_count;
    }
}
