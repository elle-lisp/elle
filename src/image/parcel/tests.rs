// audited: 2026-12-24
//! A parcel between two heaps of one thread: the pages it moves, the names it carries, and the counts it moves.
//!
//! docs/impl/send/parcel.md
//! docs/impl/send/plan.md

use super::*;
use crate::value::build;
use crate::value::fiberheap::regionpool::{header_if_valid, header_of_page_ptr};
use crate::value::SymbolId;

mod carried;
mod graphemes;
mod owned;
mod refusals;
mod syntax;

/// A heap with its default trait tables built, as VM init leaves one.
fn traited_heap() -> FiberHeap {
    let mut heap = FiberHeap::new();
    crate::primitives::traitregistry::init_default_traits(&mut heap);
    heap
}

/// Seal `root` out of `heap`, failing the test with the refusal.
fn parcel_of(heap: &mut FiberHeap, memo: &SymbolTable, root: Value) -> Parcel {
    Parcel::seal(heap, memo, root).unwrap_or_else(|e| panic!("the seal refused: {e}"))
}

/// Attach `parcel` to `heap`, failing the test with the refusal.
fn attach(parcel: Parcel, heap: &mut FiberHeap, memo: &mut SymbolTable) -> Attached {
    parcel
        .attach(heap, memo)
        .unwrap_or_else(|e| panic!("the attach refused: {e}"))
}

/// The region an attach answered for a heap root.
fn region_of(got: &Attached) -> RuntimeRegion {
    got.region.expect("a heap root arrives with its region")
}

/// The list of `n` heap strings `a heap word 0` … in a region of `heap`: two objects
/// a word, a pair and a string.
fn words(heap: &mut FiberHeap, n: usize) -> Value {
    let region = heap.new_runtime_region();
    let items: Vec<Value> = (0..n)
        .map(|i| build::string(heap, format!("a heap word {i}"), region))
        .collect();
    build::list(heap, items, region)
}

// The counter-factual is the sender's own pointer: read it after the drop
// below, and the read lands in pages the dropped heap gave back to the OS.
// Only the pages the parcel took with it are still mapped.
#[test]
fn a_parcel_outlives_the_heap_that_sealed_it() {
    let mut src = traited_heap();
    let root = words(&mut src, 64);
    let parcel = parcel_of(&mut src, &SymbolTable::new(), root);
    drop(src);

    let mut dst = traited_heap();
    let got = attach(parcel, &mut dst, &mut SymbolTable::new());
    let want = words(&mut dst, 64);
    assert_eq!(got.root, want, "the attached list reads back different");
    assert_eq!(
        dst.owning_region_of(got.root),
        got.region,
        "the root lies outside the attached region"
    );
    dst.decref_region_if_present(region_of(&got));
}

// A decode would build every object again in the receiver, and claim a page
// for each page the sender filled.
#[test]
fn an_attach_claims_no_page() {
    let mut src = traited_heap();
    let root = words(&mut src, 5_000);
    let parcel = parcel_of(&mut src, &SymbolTable::new(), root);
    let mut dst = traited_heap();
    let claims = dst.page_claims();
    let got = attach(parcel, &mut dst, &mut SymbolTable::new());
    assert_eq!(dst.page_claims(), claims, "the attach claimed pages");
    assert_eq!(got.root.list_to_vec().map(|v| v.len()), Ok(5_000));
    dst.decref_region_if_present(region_of(&got));
}

// A page keeps its address across the move, so its header is what tells the
// two stores apart. The witness is a page the receiver claimed itself.
#[test]
fn every_attached_page_names_the_receiving_store() {
    let mut src = traited_heap();
    let root = words(&mut src, 2_000);
    let parcel = parcel_of(&mut src, &SymbolTable::new(), root);
    let mut dst = traited_heap();
    let near = dst.new_runtime_region();
    let witness = build::string(&mut dst, "a witness string", near);
    let page = dst.region_page_size();
    let ptr = witness.as_heap_ptr().expect("a string is a heap value");
    let (_, own) = unsafe { header_of_page_ptr(ptr, page) };

    let got = attach(parcel, &mut dst, &mut SymbolTable::new());
    let region = region_of(&got);
    let layouts = dst.region_pool(region).expect("live").page_layouts();
    assert!(layouts.len() > 1, "the parcel holds one page");
    for l in &layouts {
        let (id, stamp) = unsafe { header_if_valid(l.base, l.len) }.expect("a stamped page");
        assert_eq!(id, region.get(), "a page names another region");
        assert_eq!(stamp.store, own.store, "a page names another store");
        assert_eq!(stamp.generation, dst.region_generation(region.get()));
    }
    dst.decref_region_if_present(region);
}

// The receiver's memo learns each spelling from the parcel, inside a graph
// and as a root of its own, which is an immediate and has no region.
#[test]
fn the_receiver_spells_names_it_never_interned() {
    let mut memo = SymbolTable::new();
    let symbol = Value::symbol(memo.intern("parcel-only-symbol"));
    let keyword = Value::keyword_from_hash(memo.keyword("parcel-only-keyword"));
    let mut src = traited_heap();
    let region = src.new_runtime_region();
    let root = build::list(&mut src, vec![symbol, keyword], region);
    let mut dst = traited_heap();

    let mut seen = SymbolTable::new();
    let got = attach(parcel_of(&mut src, &memo, root), &mut dst, &mut seen);
    assert_eq!(
        seen.name(SymbolId::of("parcel-only-symbol")),
        Some("parcel-only-symbol")
    );
    assert_eq!(
        seen.keyword_name(keyword.payload),
        Some("parcel-only-keyword")
    );
    dst.decref_region_if_present(region_of(&got));

    let mut alone = SymbolTable::new();
    let got = attach(parcel_of(&mut src, &memo, symbol), &mut dst, &mut alone);
    assert_eq!((got.root, got.region), (symbol, None));
    assert_eq!(
        alone.name(SymbolId::of("parcel-only-symbol")),
        Some("parcel-only-symbol")
    );
}

// A region leaves the sender by a detach, which is no free, and joins the
// receiver by an attach, which is no mint. The receiver's free is a free.
#[test]
fn a_move_balances_the_region_counters() {
    let mut src = traited_heap();
    let root = words(&mut src, 8);
    let (regions, objects, before) = (src.active_region_count(), src.len(), src.reclaim_counters());
    let parcel = parcel_of(&mut src, &SymbolTable::new(), root);
    let after = src.reclaim_counters();
    assert_eq!(
        after.detaches,
        before.detaches + 1,
        "the seal detached nothing"
    );
    assert_eq!(
        after.region_frees, before.region_frees,
        "a detach counted as a free"
    );
    assert_eq!(
        src.active_region_count(),
        regions,
        "the scratch region stayed"
    );
    assert_eq!(
        src.len(),
        objects,
        "the scratch region's objects stayed counted"
    );

    let mut dst = traited_heap();
    let (regions, objects, before) = (dst.active_region_count(), dst.len(), dst.reclaim_counters());
    let got = attach(parcel, &mut dst, &mut SymbolTable::new());
    assert_eq!(dst.reclaim_counters().attaches, before.attaches + 1);
    assert_eq!(dst.active_region_count(), regions + 1);
    assert_eq!(
        dst.len(),
        objects + 16,
        "eight pairs and eight strings arrived uncounted"
    );
    dst.decref_region_if_present(region_of(&got));
    assert_eq!(dst.reclaim_counters().region_frees, before.region_frees + 1);
    assert_eq!((dst.active_region_count(), dst.len()), (regions, objects));
}

// A default traitset is the receiver's own, so a receiver without the tables
// cannot answer the slot. The refusal leaves the receiver as it was.
#[test]
fn a_heap_without_default_tables_refuses_the_attach() {
    let mut src = traited_heap();
    let region = src.new_runtime_region();
    let root = build::string(&mut src, "a traited string", region);
    let parcel = parcel_of(&mut src, &SymbolTable::new(), root);
    let mut bare = FiberHeap::new();
    let regions = bare.active_region_count();
    match parcel.attach(&mut bare, &mut SymbolTable::new()) {
        Err(ImageError::Unsupported(text)) => {
            assert!(text.contains("default trait table"), "{text}")
        }
        Err(e) => panic!("the attach failed otherwise: {e}"),
        Ok(_) => panic!("a heap with no default tables attached a traited string"),
    }
    assert_eq!(
        bare.active_region_count(),
        regions,
        "the refusal left a region"
    );
}

// Sealing promises that every reference is a self-edge, so the detach checks
// it and names what broke it.
#[test]
fn detaching_a_region_with_an_outgoing_edge_panics_naming_it() {
    let mut heap = traited_heap();
    let far = heap.new_runtime_region();
    let text = build::string(&mut heap, "a far string", far);
    let near = heap.new_runtime_region();
    build::array(&mut heap, [text], near);
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        heap.detach_region(near);
    }))
    .expect_err("the detach took a region with an outgoing edge");
    let text = panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default();
    assert!(
        text.contains(&format!("outgoing edge to region {far}")),
        "the panic does not name the edge: {text}"
    );
    assert_eq!(
        heap.region_rc(near),
        1,
        "the refused detach moved the region"
    );
}
