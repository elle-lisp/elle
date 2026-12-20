// audited: 2026-12-20
//! Detach in place: a region whose only reference the caller holds, and whose objects reach nothing else, moves with no copy.
//!
//! docs/impl/send/detach.md
//! docs/impl/send/parcel.md
//!
//! The counter-factual for each admission is the copy: a seal claims a page for
//! every page it fills, so a test that reads no page claim fails on it. Each
//! refusal checks that the heap reads as it did before, because the caller then
//! seals a copy of the same value.

use super::*;
use crate::value::heap::{HeapTag, TableKey};
use std::collections::BTreeMap;

/// Detach `root` in place, failing the test where the detach answers nothing.
fn detached(heap: &mut FiberHeap, memo: &SymbolTable, root: Value) -> Parcel {
    Parcel::detach_owned(heap, memo, root).expect("the detach refused a region it admits")
}

/// The `traits` field of the heap value `v`.
fn traits_of(v: Value) -> Value {
    unsafe { crate::value::heap::deref(v).traits() }
}

/// What a refused detach must leave as it was: the live regions, the counted
/// objects, the root region's count and the detach counter.
fn census(heap: &FiberHeap, region: RuntimeRegion) -> (usize, usize, u32, u64) {
    let detaches = heap.reclaim_counters().detaches;
    (
        heap.active_region_count(),
        heap.len(),
        heap.region_rc(region),
        detaches,
    )
}

/// Assert `detach_owned` answers nothing for `root` in `region`, and leaves the
/// heap as it found it.
fn refused(heap: &mut FiberHeap, region: RuntimeRegion, root: Value, why: &str) {
    let before = census(heap, region);
    assert!(
        Parcel::detach_owned(heap, &SymbolTable::new(), root).is_none(),
        "the detach admitted {why}"
    );
    assert_eq!(
        census(heap, region),
        before,
        "a refusal changed the heap: {why}"
    );
}

#[test]
fn a_fresh_region_detaches_with_no_page_claimed() {
    let mut src = traited_heap();
    let region = src.new_runtime_region();
    let root = build::zeroed_bytes(&mut src, 1 << 20, region);
    let claims = src.page_claims();
    let parcel = detached(&mut src, &SymbolTable::new(), root);
    assert_eq!(src.page_claims(), claims, "the detach claimed pages");
    drop(src);

    let mut dst = traited_heap();
    let got = attach(parcel, &mut dst, &mut SymbolTable::new());
    assert_eq!(got.root.as_bytes().map(<[u8]>::len), Some(1 << 20));
    assert!(got
        .root
        .as_bytes()
        .is_some_and(|b| b.iter().all(|&x| x == 0)));
    dst.decref_region_if_present(region_of(&got));
}

// The worker's result goes through `seal_owned`, which no Elle program can
// watch once the body has answered.
#[test]
fn seal_owned_detaches_a_fresh_string_with_no_page_claimed() {
    let mut src = traited_heap();
    let region = src.new_runtime_region();
    let text = "a string one native built, longer than any inline one";
    let root = build::string(&mut src, text, region);
    let claims = src.page_claims();
    let parcel = Parcel::seal_owned(&mut src, &SymbolTable::new(), root)
        .unwrap_or_else(|e| panic!("the seal refused: {e}"));
    assert_eq!(src.page_claims(), claims, "seal_owned copied the string");

    let mut dst = traited_heap();
    let got = attach(parcel, &mut dst, &mut SymbolTable::new());
    let near = dst.new_runtime_region();
    let want = build::string(&mut dst, text, near);
    assert_eq!(got.root, want);
    dst.decref_region_if_present(region_of(&got));
}

// A mutable store keeps its contents in an extent of its region's pages, so it
// moves with the region.
#[test]
fn a_mutable_store_detaches_with_its_extent() {
    let mut src = traited_heap();
    let region = src.new_runtime_region();
    let root = build::bytes_mut(&mut src, vec![7u8; 100_000], region);
    let parcel = detached(&mut src, &SymbolTable::new(), root);

    let mut dst = traited_heap();
    let got = attach(parcel, &mut dst, &mut SymbolTable::new());
    let read = got.root.bytes_mut_read().expect("an @bytes arrives");
    assert_eq!(read.len(), 100_000);
    assert!(read.iter().all(|&x| x == 7), "the extent arrived changed");
    drop(read);
    dst.decref_region_if_present(region_of(&got));
}

// A default traitset is the sender's own table. The receiver must read its
// own, or a trait call after the sender's heap is gone reads freed pages.
#[test]
fn a_detached_collection_takes_the_receivers_default_traits() {
    let mut src = traited_heap();
    let region = src.new_runtime_region();
    let root = build::array(&mut src, [Value::int(1), Value::int(2)], region);
    assert_eq!(traits_of(root), src.default_traits_for(HeapTag::LArray));
    let parcel = detached(&mut src, &SymbolTable::new(), root);
    drop(src);

    let mut dst = traited_heap();
    let got = attach(parcel, &mut dst, &mut SymbolTable::new());
    assert_eq!(
        traits_of(got.root).to_bits(),
        dst.default_traits_for(HeapTag::LArray).to_bits(),
        "the array kept the sender's traitset"
    );
    dst.decref_region_if_present(region_of(&got));
}

// A default traitset lives in the heap's root region, and each value that
// names one counts a reference to it. The detach takes the value away, so it
// gives the count back.
#[test]
fn a_detach_gives_back_each_default_traits_reference() {
    let mut src = traited_heap();
    let home = src
        .root_region_slot()
        .expect("the tables built the root region");
    let rc = src.region_rc(home);
    let region = src.new_runtime_region();
    let one = build::string(&mut src, "the first string of three", region);
    let two = build::string(&mut src, "the second string of three", region);
    let root = build::array(&mut src, [one, two], region);
    let parcel = detached(&mut src, &SymbolTable::new(), root);
    assert_eq!(
        src.region_rc(home),
        rc,
        "the detach kept a traits reference"
    );
    drop(parcel);
}

// A struct key is a keyword hash, so only the parcel can teach the receiver
// how to spell it.
#[test]
fn a_detached_struct_carries_its_key_spellings() {
    let mut memo = SymbolTable::new();
    let key = memo.keyword("detach-only-key");
    let mut src = traited_heap();
    let region = src.new_runtime_region();
    let fields = BTreeMap::from([(TableKey::Keyword(key), Value::int(3))]);
    let root = build::struct_from(&mut src, fields, region);
    let parcel = detached(&mut src, &memo, root);

    let mut dst = traited_heap();
    let mut seen = SymbolTable::new();
    let got = attach(parcel, &mut dst, &mut seen);
    assert_eq!(seen.keyword_name(key), Some("detach-only-key"));
    dst.decref_region_if_present(region_of(&got));
}

#[test]
fn a_detach_in_place_counts_one_detach_and_no_free() {
    let mut src = traited_heap();
    let region = src.new_runtime_region();
    let root = build::string(&mut src, "a string counted out of its store", region);
    let (regions, objects, before) = (src.active_region_count(), src.len(), src.reclaim_counters());
    let parcel = detached(&mut src, &SymbolTable::new(), root);
    let after = src.reclaim_counters();
    assert_eq!(after.detaches, before.detaches + 1);
    assert_eq!(after.region_frees, before.region_frees);
    assert_eq!(src.active_region_count(), regions - 1);
    assert_eq!(src.len(), objects - 1, "the string stayed counted");
    drop(parcel);
}

#[test]
fn a_region_another_holder_counts_is_refused() {
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    let root = build::string(&mut heap, "a string with two holders", region);
    heap.incref_region(region);
    refused(&mut heap, region, root, "a region at two references");
}

#[test]
fn a_value_with_a_part_in_another_region_is_refused() {
    let mut heap = traited_heap();
    let far = heap.new_runtime_region();
    let text = build::string(&mut heap, "a string in a far region", far);
    let near = heap.new_runtime_region();
    let root = build::array(&mut heap, [text], near);
    refused(
        &mut heap,
        near,
        root,
        "an array whose element lies elsewhere",
    );
}

#[test]
fn a_region_another_region_holds_is_refused() {
    let mut heap = traited_heap();
    let near = heap.new_runtime_region();
    let root = build::string(&mut heap, "a string another region holds", near);
    let far = heap.new_runtime_region();
    build::array(&mut heap, [root], far);
    refused(&mut heap, near, root, "a region with an incoming edge");
}

// A user table is no default traitset, so the receiver has nothing to answer
// the field with. The copy carries the table; the detach cannot.
#[test]
fn a_user_trait_table_is_refused() {
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    let table = build::struct_from(&mut heap, BTreeMap::new(), region);
    let root = build::array_mut_with_traits(&mut heap, &[Value::int(1)], table, region);
    refused(&mut heap, region, root, "a user trait table");
}

#[test]
fn a_carried_value_is_refused() {
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    let root = build::external(&mut heap, "test/external", 5u32, region);
    refused(&mut heap, region, root, "an external");
}

#[test]
fn an_immediate_is_refused() {
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    refused(&mut heap, region, Value::int(5), "an immediate");
}
