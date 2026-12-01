// audited: 2026-11-29
//! An attached region's free under `--trace=guardfree`: each default-traits reference goes once, each carried value once.
//!
//! docs/impl/send/parcel.md
//! docs/impl/region/diagnostics.md
//!
//! Its own binary: `config::init` is process-global, the guard installs a
//! SIGSEGV handler, and every page this process frees afterwards leaks on
//! purpose.
//
// The trap is the attach's own references. Each default traitset the parcel
// names is counted from the new region, and each carried sender is a
// destructor the region runs. A free that releases a count twice drops the
// receiver's trait tables while live values name them, and one that runs a
// destructor twice drops a crossbeam sender twice.

use elle::hir::region::RuntimeRegion;
use elle::image::Parcel;
use elle::runtime::Runtime;
use elle::value::{HeapTag, Value};

/// Evaluate `source` in `rt`.
fn eval(rt: &mut Runtime, source: &str) -> Value {
    let (vm, symbols, cctx) = rt.parts();
    elle::eval_all(source, symbols, vm, cctx, "<parcel-guardfree>").expect("eval")
}

/// Call the closure `f` of `rt` with no arguments. A `def` does not outlive
/// the evaluation that made it, so a later step reaches the channel through a
/// closure the first evaluation answered.
fn call(rt: &mut Runtime, f: Value) -> Value {
    let (vm, _, _) = rt.parts();
    vm.call_closure(f, &[]).expect("call")
}

/// The region of the receiver's default traitset for each of `tags`, with its
/// reference count.
fn trait_counts(rt: &mut Runtime, tags: &[HeapTag]) -> Vec<u32> {
    let heap = rt.heap();
    tags.iter()
        .map(|&tag| {
            let table = heap.default_traits_for(tag);
            let ptr = table.as_heap_ptr().expect("a built default traitset");
            let region = RuntimeRegion::new(heap.region_of_ptr(ptr)).expect("a real region");
            heap.region_rc(region)
        })
        .collect()
}

#[test]
fn an_attached_regions_free_releases_what_the_attach_counted() {
    let mut cfg = elle::config::Config::default();
    cfg.trace_keywords.push("guardfree".to_string());
    elle::config::init(cfg);

    // Guarding is armed by `init_stdlib`, on the thread that runs it, which is
    // the thread every free below runs on.
    let mut src = Runtime::new();
    let parts = eval(
        &mut src,
        "(let [c (chan)]
           [[(get c 0) (string \"one\") (string \"two\")]
            (fn [] (chan/close (get c 0)))
            (fn [] (get (chan/recv (get c 1)) 0))])",
    );
    let parts = parts.as_array().expect("an array").to_vec();
    let (root, close, state) = (parts[0], parts[1], parts[2]);
    let parcel = {
        let (heap, memo) = src.heap_and_symbols();
        Parcel::seal(heap, memo, root).expect("the seal")
    };
    call(&mut src, close);

    let mut dst = Runtime::new();
    let tags = [HeapTag::LArray, HeapTag::LString];
    let before = trait_counts(&mut dst, &tags);
    let moved = {
        let (heap, memo) = dst.heap_and_symbols();
        parcel.attach(heap, memo).expect("the attach")
    };
    let counted = trait_counts(&mut dst, &tags);
    assert!(
        counted.iter().zip(&before).all(|(c, b)| c > b),
        "the attach counted no default traitset: {before:?} then {counted:?}"
    );
    assert_eq!(
        call(&mut src, state),
        Value::keyword("empty"),
        "the moved sender is gone"
    );

    let region = moved.region.expect("a heap root arrives with its region");
    dst.heap().decref_region_if_present(region);
    assert_eq!(
        trait_counts(&mut dst, &tags),
        before,
        "the free did not release each default traitset once"
    );
    assert_eq!(
        call(&mut src, state),
        Value::keyword("disconnected"),
        "the free did not drop the carried sender"
    );
}
