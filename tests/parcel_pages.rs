// audited: 2026-12-16
//! A parcel's pages move with no new mapping, and a backing mapping goes when its last page does.
//!
//! docs/impl/send/parcel.md
//! docs/impl/region/pagecache.md
//!
//! Tests that allocate region pages must share one lock in this binary.
//
// The list is large enough that sealing it claims standalone pages even if
// the smaller pages can fit in the source heap's existing slabs. The attach
// would map more bytes if it copied the list at the receiver.

use elle::image::Parcel;
use elle::value::fiberheap::{mapped_bytes, mapping_count, FiberHeap};
use elle::value::{HeapObject, Pair, Value};
use elle::SymbolTable;

/// One gauge window at a time.
static GAUGE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The list `(0 1 … n-1)`, reversed, in one region of `heap`: several pages of
/// pairs once `n` is large.
fn long_list(heap: &mut FiberHeap, n: i64) -> Value {
    let region = heap.new_runtime_region();
    let mut list = Value::EMPTY_LIST;
    for i in 0..n {
        list = heap.alloc_in_region(HeapObject::Pair(Pair::new(Value::int(i), list)), region);
    }
    list
}

#[test]
fn a_move_maps_and_unmaps_no_page() {
    let _gauge = GAUGE.lock().unwrap_or_else(|e| e.into_inner());
    let mut src = FiberHeap::new();
    let root = long_list(&mut src, 20_000);
    let base = mapped_bytes();
    let parcel = Parcel::seal(&mut src, &SymbolTable::new(), root).expect("the seal");
    let sealed = mapped_bytes();
    assert!(sealed > base, "the seal mapped no page");

    let mut dst = FiberHeap::new();
    let moved = parcel
        .attach(&mut dst, &mut SymbolTable::new())
        .expect("the attach");
    assert_eq!(
        mapped_bytes(),
        sealed,
        "the attach mapped or unmapped pages"
    );
    assert_eq!(moved.root.list_to_vec().map(|v| v.len()), Ok(20_000));
    drop(dst);
    assert_eq!(
        mapped_bytes(),
        base,
        "the receiving heap went, and the parcel's pages stayed mapped"
    );
}

#[test]
fn a_parcel_nobody_attaches_unmaps_its_pages() {
    let _gauge = GAUGE.lock().unwrap_or_else(|e| e.into_inner());
    let mut src = FiberHeap::new();
    let root = long_list(&mut src, 20_000);
    let base = mapped_bytes();
    let base_count = mapping_count();
    let parcel = Parcel::seal(&mut src, &SymbolTable::new(), root).expect("the seal");
    assert!(mapped_bytes() > base, "the seal mapped no page");
    assert!(mapping_count() > base_count);
    drop(parcel);
    assert_eq!(mapped_bytes(), base, "the dropped parcel left pages mapped");
    assert_eq!(mapping_count(), base_count);
}

#[cfg(target_os = "linux")]
#[test]
fn the_last_slab_slot_releases_one_backing_mapping() {
    let _gauge = GAUGE.lock().unwrap_or_else(|e| e.into_inner());
    let base = mapping_count();
    let mut heap = FiberHeap::new();
    for i in 0..2 {
        let region = heap.new_runtime_region();
        let _ = heap.alloc_in_region(
            HeapObject::Pair(Pair::new(Value::int(i), Value::NIL)),
            region,
        );
        assert_eq!(mapping_count(), base + 1);
    }
    drop(heap);
    assert_eq!(mapping_count(), base);
}
