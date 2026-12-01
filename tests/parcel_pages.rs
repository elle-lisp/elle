// audited: 2026-11-29
//! A parcel's pages are mapped once: a move maps and unmaps none, and a parcel nobody attaches unmaps them.
//!
//! docs/impl/send/parcel.md
//!
//! Its own binary: `mapped_bytes` is one process-wide counter, and a test
//! that allocates region pages beside these would move it.
//
// Every heap here is fresh, so its page pool caches nothing and each page a
// seal claims is a fresh mapping. The counter-factual is a move that copies at
// the receiver: the attach would then map as many bytes again.

use elle::image::Parcel;
use elle::value::fiberheap::{mapped_bytes, FiberHeap};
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
    let parcel = Parcel::seal(&mut src, &SymbolTable::new(), root).expect("the seal");
    assert!(mapped_bytes() > base, "the seal mapped no page");
    drop(parcel);
    assert_eq!(mapped_bytes(), base, "the dropped parcel left pages mapped");
}
