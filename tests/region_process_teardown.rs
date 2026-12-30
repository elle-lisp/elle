// audited: 2026-12-30
//! The process-teardown contract: after a run, every region frees by its count reaching zero.
//!
//! docs/impl/region/rules.md
//!
//! `elle foo.lisp` ≡ `(eval (wrap-in-letrec (read-all (slurp "foo.lisp"))))`.
//! After the run completes and its result is dropped, the world returns to its
//! pre-`main` state. Every region is reclaimed *by RC reaching zero* (roots
//! dropped → cascade), never by iterating the region table. Nothing survives in
//! a region: native-fns are immediates (no region, no heap cell).
//!
//! All three entry paths (file run, REPL exit, embedding) drive one `Runtime`,
//! so this test exercises the embedding path and thereby the shared teardown
//! every path uses.
//!
//! This is its own test binary so its repeated full-`Runtime` build/teardown
//! cycles and residue inspection stay isolated from the shared integration-test
//! binary.

use elle::pipeline::compile_file;
use elle::runtime::Runtime;

#[path = "region_process_teardown/census.rs"]
mod census;
#[path = "region_process_teardown/diagnostics.rs"]
mod diagnostics;
#[path = "region_process_teardown/growth.rs"]
mod growth;
#[path = "region_process_teardown/io.rs"]
mod io;
#[path = "region_process_teardown/modules.rs"]
mod modules;
#[path = "region_process_teardown/reassign.rs"]
mod reassign;

fn census(rt: Runtime, src: &str) {
    census_with(rt, Some(src));
}

fn census_with(mut rt: Runtime, src: Option<&str>) {
    if let Some(src) = src {
        // `value` is `Copy`; scope the disjoint parts() borrows so the heap
        // borrow for the root registration below does not alias them.
        let value = {
            let (vm, symbols, cctx) = rt.parts();
            let result = compile_file(src, symbols, cctx, "<census>").expect("compiles");
            vm.execute_scheduled(&result, cctx).expect("runs")
        };
        // The program value is handed to the embedding caller with one owning
        // reference ("ownership transfer"). Dropping the `Value` is a no-op (it
        // is `Copy`); the caller owes a release. Routing it through the
        // process-root registry lets the teardown sweep consume it.
        // `register_process_root` takes the heap first.
        elle::value::arena::register_process_root(
            rt.heap(),
            value,
            elle::value::arena::RootRef::Take,
        );
    }
    let report = rt.teardown();
    report_census(rt.heap(), &report);
}

/// The references a surviving region carries that no other survivor's contents
/// explain: `(id, rc, in_degree)` for every region whose rc exceeds its
/// in-degree. Each remainder is a claim held outside the region graph, so no
/// release the region system reaches can ever balance it. These are the leak
/// roots of docs/impl/region/rules.md, and everything else in the residue is
/// their cascade shadow.
fn unexplained_references(
    heap: &elle::value::fiberheap::FiberHeap,
    report: &elle::runtime::TeardownReport,
) -> Vec<(u32, u32, u32)> {
    let mut indegree: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
    for (_, to) in heap.cross_ref_edges() {
        *indegree.entry(to).or_insert(0) += 1;
    }
    report
        .regions
        .iter()
        .filter_map(|&(id, rc, _objs)| {
            let ind = indegree.get(&id).copied().unwrap_or(0);
            (rc > ind).then_some((id, rc, ind))
        })
        .collect()
}

/// Run `src` on `rt`, tear the runtime down, and describe every region left
/// pinned from outside the region graph. Empty is the contract
/// (docs/impl/region/rules.md); each entry is a claim no release the region
/// system reaches can balance.
fn pinned_after_teardown(mut rt: Runtime, src: &str) -> Vec<String> {
    let value = {
        let (vm, symbols, cctx) = rt.parts();
        let result = compile_file(src, symbols, cctx, "<unexplained>").expect("compiles");
        vm.execute_scheduled(&result, cctx).expect("runs")
    };
    // The program value reaches the caller with one owning reference; route it
    // through the process-root registry so the sweep consumes it, or it reports
    // as an unexplained reference of the caller's own making.
    elle::value::arena::register_process_root(rt.heap(), value, elle::value::arena::RootRef::Take);
    let report = rt.teardown();
    let heap = rt.heap();
    unexplained_references(heap, &report)
        .iter()
        .map(|&(id, rc, ind)| {
            format!(
                "region {id} rc={rc} in-edges={ind} tags={:?}",
                heap.region_tags(id)
            )
        })
        .collect()
}

/// One line per surviving region, plus the leak roots grouped by tag signature.
fn report_census(heap: &elle::value::fiberheap::FiberHeap, report: &elle::runtime::TeardownReport) {
    eprintln!("census: {} regions survive teardown", report.live_regions);
    let roots = unexplained_references(heap, report);
    let shadow = report.regions.len() - roots.len();
    let mut root_classes: std::collections::HashMap<String, (usize, u32)> =
        std::collections::HashMap::new();
    for &(id, rc, ind) in &roots {
        let mut tags: Vec<String> = heap
            .region_tags(id)
            .iter()
            .map(|t| format!("{t:?}"))
            .collect();
        tags.sort();
        tags.dedup();
        let e = root_classes.entry(tags.join("+")).or_insert((0, 0));
        e.0 += 1;
        e.1 += rc - ind;
    }
    let mut classes: Vec<_> = root_classes.into_iter().collect();
    classes.sort_by_key(|(_, (n, _))| std::cmp::Reverse(*n));
    eprintln!("leak-graph roots by tag class (regions, unexplained refs):");
    for (tags, (n, ext)) in &classes {
        eprintln!("  {n:>6} regions  {ext:>6} unexplained refs  [{tags}]");
    }
    eprintln!("  {shadow:>6} regions fully explained by live cross-refs (cascade shadow)");
    if report.regions.len() <= 64 {
        heap.debug_dump();
        eprintln!("edges: {:?}", heap.cross_ref_edges());
    }
}

/// Live-region population bucketed by tag class (sorted+deduped tag signature),
/// read from the current heap WITHOUT a teardown. The growth analogue of
/// `report_census`: snapshot this, do work, snapshot again, diff the buckets.
fn region_class_histogram(
    heap: &elle::value::fiberheap::FiberHeap,
) -> std::collections::BTreeMap<String, usize> {
    let mut hist: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for (id, _rc, _objs) in heap.region_info_vec() {
        if id == 1 {
            continue; // retired id 1 — never minted, never a leak
        }
        let mut tags: Vec<String> = heap
            .region_tags(id)
            .iter()
            .map(|t| format!("{t:?}"))
            .collect();
        tags.sort();
        tags.dedup();
        *hist.entry(tags.join("+")).or_insert(0) += 1;
    }
    hist
}

/// The live-region histogram after one warm-up compile of `src`, and after `n`
/// more compiles in the same runtime, which is then torn down. The warm-up
/// absorbs any one-time lazy init, so the difference is steady-state
/// per-compile residue, not first-call setup.
fn histograms_over_compiles(
    src: &str,
    n: usize,
) -> (
    std::collections::BTreeMap<String, usize>,
    std::collections::BTreeMap<String, usize>,
) {
    let mut rt = Runtime::new();
    let histograms = {
        let (vm, symbols, cctx) = rt.parts();
        let _ = compile_file(src, symbols, cctx, "<census>").expect("compiles");
        let base = region_class_histogram(vm.heap());
        for _ in 0..n {
            let _ = compile_file(src, symbols, cctx, "<census>").expect("compiles");
        }
        (base, region_class_histogram(vm.heap()))
    };
    let _ = rt.teardown();
    histograms
}

fn per_compile_growth_one(label: &str, src: &str) {
    let n: usize = 20;
    let (base, after) = histograms_over_compiles(src, n);

    let mut total: i64 = 0;
    let mut classes: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    classes.extend(base.keys().cloned());
    classes.extend(after.keys().cloned());
    let mut parts: Vec<String> = Vec::new();
    for class in &classes {
        let b = *base.get(class).unwrap_or(&0) as i64;
        let a = *after.get(class).unwrap_or(&0) as i64;
        if a != b {
            total += a - b;
            parts.push(format!("{}+{}", class, (a - b) as f64 / n as f64));
        }
    }
    eprintln!(
        "{label} {:>5.1}/compile  [{}]",
        total as f64 / n as f64,
        parts.join(", ")
    );
}
