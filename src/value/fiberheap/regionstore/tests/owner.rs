// audited: 2026-12-03
//! Which live region of a store owns a pointer: the answer in each case, and what one answer costs.
//!
//! docs/impl/region/generations.md

use super::super::super::pagepool::base_page;
use super::super::super::regionpool::HEADER_SIZE;
use super::*;

/// Pages of the many-page region: enough that a scan of them shows.
const PAGES: usize = 32;

/// The payload pointer of a heap value.
fn ptr_of(v: Value) -> *const () {
    v.as_heap_ptr().expect("a heap value")
}

// The counter-factual: a resolver that asks the named region whether any of
// its pages holds the pointer compares every page before the last one.
#[test]
fn a_resolution_compares_one_page_of_a_region_that_holds_many() {
    let mut store = RegionStore::default();
    for _ in 0..PAGES {
        // Too large to share a page under the 4 MiB cap, and never written.
        store.alloc_room::<u8>(rr(2), 3 << 20);
    }
    let v = store.alloc_obj(rr(2), cons_obj());
    assert!(
        store.region_pool(rr(2)).expect("live").page_count() >= PAGES,
        "each chunk must take a page of its own, or this test proves nothing"
    );

    let before = RegionPool::page_probes();
    assert_eq!(store.owning_region(ptr_of(v)), 2);
    assert_eq!(
        RegionPool::page_probes() - before,
        1,
        "owning_region compared more than the one page the header names"
    );

    let before = RegionPool::page_probes();
    assert_eq!(store.region_of_ptr(ptr_of(v)), 2);
    assert_eq!(
        RegionPool::page_probes() - before,
        1,
        "region_of_ptr compared more than the one page the header names"
    );
}

#[test]
fn a_value_resolves_to_the_region_it_was_born_in() {
    let mut store = RegionStore::default();
    store.alloc_obj(rr(2), cons_obj());
    let v = store.alloc_obj(rr(3), cons_obj());
    assert_eq!(store.owning_region(ptr_of(v)), 3);
}

// The region, not its owner: a hold climbs to the reclamation root itself,
// and a resolver that climbed too would hide the member from the funnel.
#[test]
fn an_owned_value_resolves_to_its_own_region() {
    let mut store = RegionStore::default();
    store.alloc_obj(rr(2), cons_obj());
    let v = store.alloc_obj(rr(3), cons_obj());
    store.adopt_region(rr(2), rr(3));
    assert_eq!(store.owning_region(ptr_of(v)), 3);
}

// The trap: the cached page keeps the dead region's header, so the walk still
// finds a base that names region 3.
#[test]
fn a_value_of_a_freed_region_resolves_to_none() {
    let mut store = RegionStore::default();
    store.alloc_obj(rr(2), cons_obj());
    let v = store.alloc_obj(rr(3), cons_obj());
    store.decref(rr(3));
    assert!(
        store.pool.cached_bytes() > 0,
        "the freed page must sit in the cache, or this test proves nothing"
    );
    assert_eq!(store.owning_region(ptr_of(v)), 0);
}

// The counter-factual is a resolver that trusts the header's id: region 2 is
// live here too, so the id alone would name it.
#[test]
fn a_value_of_another_store_resolves_to_none() {
    let mut mine = RegionStore::default();
    let mut theirs = RegionStore::default();
    mine.alloc_obj(rr(2), cons_obj());
    let v = theirs.alloc_obj(rr(2), cons_obj());
    assert_eq!(mine.owning_region(ptr_of(v)), 0);
    assert_eq!(theirs.owning_region(ptr_of(v)), 2);
}

// A parcel's page keeps its address, so the pointer is the same before and
// after. The store it left mints region 2 again, the id the page's new header
// names, and must still answer no region.
#[test]
fn a_parcel_resolves_in_the_store_it_joined_and_not_the_one_it_left() {
    let mut src = RegionStore::default();
    let v = src.alloc_obj(rr(2), cons_obj());
    let parcel = src.detach_region(rr(2));
    let mut dst = RegionStore::default();
    let joined = dst.attach_region(parcel);
    src.alloc_obj(rr(2), cons_obj());
    assert_eq!(
        joined.get(),
        2,
        "the two stores must share the id, or this test proves nothing"
    );
    assert_eq!(dst.owning_region(ptr_of(v)), 2);
    assert_eq!(src.owning_region(ptr_of(v)), 0);
}

// A forged base is a validating header in the middle of a larger page
// (docs/impl/region/generations.md). This one is a copy of the region's own
// first header, so it names the region that owns the pointer. A resolver that
// asks only whether the named region owns the pointer accepts it silently.
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "a forged page base")]
fn a_forged_base_that_names_its_own_region_panics_at_the_lookup() {
    let mut store = RegionStore::default();
    store.alloc_obj(rr(2), cons_obj());
    // Three base pages of room: the region's second page is four base pages,
    // and the room fills it from its second base page up.
    let room = store.alloc_room::<u8>(rr(2), 3 * base_page()) as usize;
    let pages = store.region_pool(rr(2)).expect("live").page_layouts();
    assert_eq!(pages.len(), 2, "the room must take a second page");
    assert!(pages[1].len > base_page(), "the second page must be larger");
    let forged = pages[1].base + base_page();
    assert!(room <= forged, "the forged base must lie in the room");
    // SAFETY: both are live pages of this store, and the room is unwritten.
    unsafe {
        std::ptr::copy_nonoverlapping(pages[0].base as *const u8, forged as *mut u8, HEADER_SIZE);
    }
    store.owning_region((forged + 64) as *const ());
}
