// audited: 2026-12-20
//! A worker thread's heap dies with the thread, and an unjoined result's pages die with its handle.
//!
//! docs/threads.md
//! docs/impl/send/spawn.md
//!
//! Its own binary: `backed_bytes` is one process-wide counter, and the window
//! measured below is a minute and a half wide (docs/analysis/testing.md).
//
// `os/spawn` stands a whole instance up on the worker: a VM, a symbol table, a
// compile context, and the region heap every value it builds lives in. The
// result crosses back as a copy whose pages leave the worker's heap, so
// nothing the worker allocated is reachable after the join. If the worker's heap outlives
// its thread, a program that runs workers in sequence pays for every one of
// them at once, and it pays whatever each worker left live. The `elle test`
// runner ships each corpus file to its own worker (twice, once per JIT policy),
// and a 25-file batch peaked at 13 GB that way.
//
// The gauge is `backed_bytes`: the bytes of every region page no pool has
// discarded, process-wide. `arena/page-claims` cannot serve here: it reads one
// heap's claims, and the heap in question belongs to another thread. The
// mapping gauges cannot serve either, because a discarded page keeps its
// address mapped (docs/impl/region/pagecache.md).
//
// The measurement is a SLOPE, for the same reason the leak dashboard is: what
// a worker costs while it runs is not a defect, and the caller's own heap moves
// under the window. Growth per additional worker is the defect. The
// counter-factual is a worker heap built through `VM::new`, which leaks one by
// design for VMs whose values must outlive them. Each heavy worker then left
// its whole instance backed: ~7 MB of stdlib apiece, plus anything the body
// left live.

#[path = "common/mod.rs"]
mod common;

use common::eval_source;
use elle::value::fiberheap::backed_bytes;

use elle::image::boot::{BootImage, BootSource};
use elle::runtime::Runtime;

/// One gauge window at a time. `backed_bytes` counts every thread's pages, so
/// two tests measuring at once would each read the other's workers.
static GAUGE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The program that spawns `n` heavy workers one after another, joining each
/// before the next, and answers how many it joined. Heavy (`os/spawn`, not
/// `os/spawn-vm`) is the runner's shape: the worker holds its own stdlib, which
/// is the bulk of what it maps.
fn workers_program(n: usize) -> String {
    format!(
        r#"(let [total @[]]
             (each i in (range 0 {n})
               (push total (os/join (os/spawn (fn [] (length (range 0 64)))))))
             (length total))"#
    )
}

/// Run `n` workers from a fresh runtime that boots under the process policy.
fn run_workers(n: usize) {
    eval_source(&workers_program(n), |r| {
        let v = r.expect("the workers ran and joined");
        assert_eq!(v.as_int(), Some(n as i64), "every worker was joined");
    });
}

/// Run `n` workers from `rt`.
fn run_workers_on(rt: &mut Runtime, n: usize) {
    let (vm, symbols, cctx) = rt.parts();
    let v = elle::eval_all(&workers_program(n), symbols, vm, cctx, "<test>")
        .expect("the workers ran and joined");
    assert_eq!(v.as_int(), Some(n as i64), "every worker was joined");
}

#[test]
fn worker_heap_returns_its_pages_at_join() {
    let _gauge = GAUGE.lock().unwrap_or_else(|e| e.into_inner());
    // Warm up: the caller's own stdlib is a one-time cost that must not land
    // inside the measured window.
    run_workers(1);

    let base = backed_bytes();
    run_workers(1);
    let after_one = backed_bytes().saturating_sub(base);
    run_workers(6);
    let after_seven = backed_bytes().saturating_sub(base);

    // Seven workers must not cost seven times one. The slack is one worker's
    // instance; the pre-fix reading was ~7 MB per worker, so a regression
    // clears it by a wide margin.
    assert!(
        after_seven < after_one + 4 * 1024 * 1024,
        "worker heaps outlive their threads: 1 worker left {after_one} bytes \
         of region pages backed, 7 left {after_seven} — a joined worker's heap \
         must go with it (docs/threads.md)",
    );
}

// A worker of an image-booted instance hydrates its parent's image
// (docs/impl/image/boot.md), so the pages it maps are a private mapping of the
// image file, about 9 MB apiece. The trap is the pool: it never caches such a
// page, and only the page's own drop unmaps it, so a worker heap that drops
// without releasing it leaves the mapping behind. Seven workers must not cost
// seven mappings.
#[test]
fn an_image_booted_workers_mapping_goes_with_it_at_join() {
    let _gauge = GAUGE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = common::ScratchDir::new("worker-heap-image");
    let image = || BootImage::Dir(dir.path().to_path_buf());
    drop(Runtime::with_boot_image(image()));
    let mut rt = Runtime::with_boot_image(image());
    assert_eq!(
        rt.boot_source(),
        BootSource::Image,
        "the instance did not hydrate the image the one before it stored"
    );
    run_workers_on(&mut rt, 1);

    let base = backed_bytes();
    run_workers_on(&mut rt, 1);
    let after_one = backed_bytes().saturating_sub(base);
    run_workers_on(&mut rt, 6);
    let after_seven = backed_bytes().saturating_sub(base);

    assert!(
        after_seven < after_one + 4 * 1024 * 1024,
        "a hydrated worker's mapping outlives its thread: 1 worker left \
         {after_one} bytes backed, 7 left {after_seven}",
    );
}

/// The program that spawns `n` light workers one after another, each
/// answering an array of 2·10⁵ integers, and drops each handle unjoined once
/// its worker has finished. Each worker waits for a go first, so the handle
/// reads `:pending` and hands over the completion channel, which the program
/// waits on without the join that would take the result.
fn unjoined_program(n: usize) -> String {
    format!(
        r#"(let [ended @[]]
             (each i in (range 0 {n})
               (let [[tx rx] (chan)
                     h (sys/spawn-vm (fn []
                                       (while (= :empty (get (chan/recv rx) 0)) nil)
                                       (range 0 200000)))
                     [state done] (sys/thread-state h)]
                 (chan/send tx :go)
                 (chan/select @[done])
                 (push ended state)))
             (length (filter (fn [s] (= s :pending)) ended)))"#
    )
}

/// Run `n` unjoined workers from a fresh runtime, and check that every handle
/// read `:pending` before its worker ended.
fn run_unjoined(n: usize) {
    eval_source(&unjoined_program(n), |r| {
        let v = r.expect("the workers ran and ended");
        assert_eq!(v.as_int(), Some(n as i64), "a handle was joined");
    });
}

// A finished worker's result waits in its handle's outcome slot until the
// first join. A handle that dies unjoined must take that result's pages with
// it, or a program that drops handles pays for every result it never read.
// The counter-factual is an outcome whose pages nothing unmaps: each worker
// then leaves a result of megabytes backed.
#[test]
fn an_unjoined_handle_releases_its_results_pages() {
    let _gauge = GAUGE.lock().unwrap_or_else(|e| e.into_inner());
    run_unjoined(1);

    let base = backed_bytes();
    run_unjoined(1);
    let after_one = backed_bytes().saturating_sub(base);
    run_unjoined(6);
    let after_seven = backed_bytes().saturating_sub(base);

    assert!(
        after_seven < after_one + 4 * 1024 * 1024,
        "an unjoined result outlives its handle: 1 worker left {after_one} \
         bytes backed, 7 left {after_seven}",
    );
}
