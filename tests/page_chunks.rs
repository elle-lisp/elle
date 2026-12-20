// audited: 2026-12-20
//! Region pages come from chunks: live regions make few mappings, and no discard unmaps a page.
//!
//! docs/impl/region/pagecache.md
//!
//! Its own binary, and every test holds one lock: the tests read the process's
//! address map and its mapping count.
//!
//! Linux only: on another OS each page has a mapping of its own, and a discard
//! unmaps it.
#![cfg(target_os = "linux")]
//
// The trap: while other threads map pages, the kernel hands a range one thread
// unmapped to the next mapping another makes. A probe then finds the unmapped
// page mapped again, and a test that expects an unmap passes by chance.

use elle::image::Parcel;
use elle::value::fiberheap::{mapping_count, FiberHeap};
use elle::value::{HeapObject, Pair, Value};
use elle::SymbolTable;

/// One reader of the address map at a time.
static GAUGE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The bytes of one chunk (docs/impl/region/pagecache.md).
const CHUNK: usize = 64 << 20;

fn os_page() -> usize {
    let n = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    assert!(n > 0, "sysconf(_SC_PAGESIZE) answered {n}");
    n as usize
}

/// The address of `value`'s heap object.
fn address(value: Value) -> usize {
    value.as_heap_ptr().expect("a heap value") as usize
}

/// Whether the OS page under `addr` is mapped. `mincore` answers `ENOMEM` for
/// an address no mapping covers, and 0 for a mapped page, resident or not.
fn mapped(addr: usize) -> bool {
    let page = os_page();
    let mut residency = [0u8; 1];
    let base = (addr & !(page - 1)) as *mut libc::c_void;
    unsafe { libc::mincore(base, page, residency.as_mut_ptr()) == 0 }
}

/// The one-element list `(i)`, alone in a fresh region of `heap`.
fn lone_pair(heap: &mut FiberHeap, i: i64) -> Value {
    let region = heap.new_runtime_region();
    heap.alloc_in_region(
        HeapObject::Pair(Pair::new(Value::int(i), Value::NIL)),
        region,
    )
}

/// Each region claims a page of its own, and the live ones sit in the chunks
/// their bytes span. The counter-factual gave every 64 base pages a slab
/// mapping, and one mapping per page before that.
#[test]
fn live_regions_make_few_mappings() {
    let _gauge = GAUGE.lock().unwrap_or_else(|e| e.into_inner());
    let regions = 2048;
    let before = mapping_count();
    let mut heap = FiberHeap::new();
    let mut live = Vec::new();
    for i in 0..regions {
        let region = heap.new_runtime_region();
        let pair = Pair::new(Value::int(i), Value::NIL);
        live.push((region, heap.alloc_in_region(HeapObject::Pair(pair), region)));
    }
    for (region, _) in live.iter().skip(1).step_by(2) {
        heap.decref_region(*region);
    }
    let grew = mapping_count().saturating_sub(before);
    let bound = (regions as usize * os_page()).div_ceil(CHUNK) + 1;
    assert!(
        grew <= bound as u64,
        "{regions} regions made {grew} mappings, more than the {bound} chunks their pages span"
    );
    for (_, value) in live.iter().step_by(2) {
        assert_eq!(value.list_to_vec().map(|v| v.len()), Ok(1));
    }
}

/// A heap's drop discards its pages and leaves their addresses mapped. The
/// counter-factual unmapped the heap's slab when its last slot left.
#[test]
fn a_dropped_heaps_page_stays_mapped() {
    let _gauge = GAUGE.lock().unwrap_or_else(|e| e.into_inner());
    let mut heap = FiberHeap::new();
    let addr = address(lone_pair(&mut heap, 7));
    assert!(mapped(addr), "the live page is not mapped");
    drop(heap);
    assert!(mapped(addr), "the heap's drop unmapped its page");
}

/// A parcel's page moves to another thread after the heap that claimed it is
/// gone, and that thread discards it. The counter-factual's page linked back
/// to the first heap's slab, and the discard unmapped that slab.
#[test]
fn a_page_another_thread_discards_stays_mapped() {
    let _gauge = GAUGE.lock().unwrap_or_else(|e| e.into_inner());
    let mut src = FiberHeap::new();
    let root = lone_pair(&mut src, 9);
    let parcel = Parcel::seal(&mut src, &SymbolTable::new(), root).expect("the seal");
    drop(src);
    let addr = std::thread::spawn(move || {
        let mut dst = FiberHeap::new();
        let moved = parcel
            .attach(&mut dst, &mut SymbolTable::new())
            .expect("the attach");
        assert_eq!(moved.root.list_to_vec().map(|v| v.len()), Ok(1));
        let addr = address(moved.root);
        drop(dst);
        addr
    })
    .join()
    .unwrap();
    assert!(mapped(addr), "the other thread's discard unmapped the page");
}
