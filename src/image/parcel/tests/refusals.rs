// audited: 2026-12-20
//! Detach in place refuses a value another holder counts, a graph that reaches past its region, or a store under a write.
//!
//! docs/impl/send/detach.md
//!
//! Each refusal checks that the heap reads as it did before, because the caller
//! then seals a copy of the same value.

use super::*;
use std::collections::BTreeMap;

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

// A detach under a running write would move the pages the write edits. The
// counter-factual is a scan that asks only the containers that hold values:
// an `@bytes` holds none, so its write went unasked.
#[test]
fn a_store_under_a_running_write_is_refused() {
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    let bytes = build::bytes_mut(&mut heap, vec![1, 2, 3], region);
    bytes
        .while_written(|| refused(&mut heap, region, bytes, "@bytes under a write"))
        .expect("an @bytes has an extent");
    let other = heap.new_runtime_region();
    let array = build::array_mut(&mut heap, [Value::int(1)], other);
    array
        .while_written(|| refused(&mut heap, other, array, "an @array under a write"))
        .expect("an @array has an extent");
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
