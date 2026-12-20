// audited: 2026-12-20
//! A parcel's pages move with no new page claimed, and a dropped parcel discards them.
//!
//! docs/impl/send/parcel.md
//! docs/impl/region/pagecache.md
//!
//! Tests that allocate region pages must share one lock in this binary.
//
// The list fills several pages, so the seal claims pages the source heap's
// cache cannot serve. The attach would claim more page bytes if it copied the
// list at the receiver.

use elle::image::Parcel;
use elle::value::fiberheap::{backed_bytes, mapping_count, FiberHeap};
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
fn a_move_claims_and_discards_no_page() {
    let _gauge = GAUGE.lock().unwrap_or_else(|e| e.into_inner());
    let mut src = FiberHeap::new();
    let root = long_list(&mut src, 20_000);
    let base = backed_bytes();
    let parcel = Parcel::seal(&mut src, &SymbolTable::new(), root).expect("the seal");
    let sealed = backed_bytes();
    assert!(sealed > base, "the seal claimed no page");

    let mut dst = FiberHeap::new();
    let moved = parcel
        .attach(&mut dst, &mut SymbolTable::new())
        .expect("the attach");
    assert_eq!(
        backed_bytes(),
        sealed,
        "the attach claimed or discarded pages"
    );
    assert_eq!(moved.root.list_to_vec().map(|v| v.len()), Ok(20_000));
    drop(dst);
    assert_eq!(
        backed_bytes(),
        base,
        "the receiving heap went, and the parcel's pages stayed backed"
    );
}

#[test]
fn a_parcel_nobody_attaches_discards_its_pages() {
    let _gauge = GAUGE.lock().unwrap_or_else(|e| e.into_inner());
    let mut src = FiberHeap::new();
    let root = long_list(&mut src, 20_000);
    let base = backed_bytes();
    let parcel = Parcel::seal(&mut src, &SymbolTable::new(), root).expect("the seal");
    assert!(backed_bytes() > base, "the seal claimed no page");
    let sealed_count = mapping_count();
    drop(parcel);
    assert_eq!(backed_bytes(), base, "the dropped parcel kept its pages");
    // On Linux the pages come from chunks, and a discard leaves a chunk mapped.
    // On another OS each page is a mapping of its own, and a discard unmaps it.
    let count = mapping_count();
    if cfg!(target_os = "linux") {
        assert_eq!(count, sealed_count, "the dropped parcel unmapped a chunk");
    } else {
        assert!(
            count < sealed_count,
            "the dropped parcel left its pages mapped: {count} mappings of {sealed_count}"
        );
    }
}
