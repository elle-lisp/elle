// audited: 2026-11-29
//! The region analysis and the release order it drives are a pure function of the source.
//!
//! docs/impl/region/rules.md

use super::*;

/// Rewrite every `StaticRegion(N)` in a compact-debug LIR dump to its
/// first-appearance rank. Static region ids come from a process-global
/// counter (`new_static_region`), so absolute ids legitimately differ
/// between two compiles of the same source; the *order in which slots are
/// minted and used* is what must be deterministic.
fn canonicalize_static_regions(s: &str) -> String {
    let mut ranks: HashMap<u64, usize> = HashMap::new();
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    const NEEDLE: &str = "StaticRegion(";
    while let Some(pos) = rest.find(NEEDLE) {
        let num_start = pos + NEEDLE.len();
        out.push_str(&rest[..num_start]);
        rest = &rest[num_start..];
        let num_len = rest.find(')').expect("unclosed StaticRegion(");
        let id: u64 = rest[..num_len]
            .trim()
            .trim_end_matches(',')
            .parse()
            .expect("StaticRegion id");
        let next = ranks.len();
        let rank = *ranks.entry(id).or_insert(next);
        out.push_str(&format!("#{rank}"));
        rest = &rest[num_len..];
    }
    out.push_str(rest);
    out
}

#[test]
fn region_analysis_is_deterministic_across_compiles() {
    // The region analysis (decref points, buckets, memberships) must be a
    // pure function of the source, modulo the process-global HirId counter.
    // The counterfactual: a single-pass binding-chain
    // override (hash-ordered, read-while-write) would resolve a random prefix of each
    // binding chain per compile, yielding randomly-too-early decref points and a
    // cell release that lands before a read through it. The fixpoint
    // iteration makes the result unique; this pins it.
    fn snapshot(src: &str) -> String {
        let (lowerer, _hir) = make_lowerer(src);
        let info = &lowerer.region_info;
        // HirIds come from a process-global counter shared across threads, so
        // absolute ids — and even gaps between them — jitter run to run under
        // the parallel test harness. Normalize each id to its RANK among the
        // ids this snapshot mentions: structure survives, jitter doesn't.
        let mut ids: Vec<u32> = info
            .region_data
            .values()
            .map(|d| d.decref_point.0)
            .chain(info.alloc_region.keys().map(|h| h.0))
            .chain(lowerer.decrefs_by_decref_point.keys().map(|h| h.0))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let rank = |id: u32| ids.binary_search(&id).expect("id collected above") as u32;
        let mut rd: Vec<(u32, u32)> = info
            .region_data
            .iter()
            .map(|(r, d)| (r.0, rank(d.decref_point.0)))
            .collect();
        rd.sort();
        let mut ar: Vec<(u32, u32)> = info
            .alloc_region
            .iter()
            .map(|(h, r)| (rank(h.0), r.0))
            .collect();
        ar.sort();
        let mut cr: Vec<u32> = info.call_result_regions.iter().map(|r| r.0).collect();
        cr.sort();
        let mut buckets: Vec<(u32, Vec<u32>)> = lowerer
            .decrefs_by_decref_point
            .iter()
            .map(|(h, rs)| (rank(h.0), rs.iter().map(|r| r.0).collect()))
            .collect();
        buckets.sort();
        format!(
            "region_data: {rd:?}\nalloc_region: {ar:?}\ncall_result: {cr:?}\nbuckets: {buckets:?}\nxrefs: {:?}",
            info.cross_region_refs
        )
    }
    let first = snapshot(CAPTURE_CELL_SHAPE);
    for round in 0..8 {
        let again = snapshot(CAPTURE_CELL_SHAPE);
        assert_eq!(
            first, again,
            "round {round}: region analysis produced different results for \
             the same source — a hash-iteration order dependence",
        );
    }
}

#[test]
fn release_order_is_deterministic_across_compiles() {
    // Release order may never depend on hash-map iteration: the same source
    // must lower to the identical instruction stream on every compile
    // (docs/impl/region/rules.md Rule 4), up to the process-global static-region
    // counter (canonicalized away above). Two regions sharing a decref_point
    // are enough to expose a hash-ordered emission as a cross-compile diff.
    //
    // The stream is read decoded: a frozen node holds its region slot as a bare
    // number, which the canonicalization cannot find, while `InstrRef` prints it
    // as `StaticRegion(N)`.
    fn stream(module: &FrozenModule) -> String {
        let mut out = String::new();
        for f in functions(module) {
            let view = f.view();
            for b in view.blocks() {
                out.push_str(&format!("{:?}:\n", b.label()));
                for i in b.instrs() {
                    out.push_str(&format!("  {i:?}\n"));
                }
                out.push_str(&format!("  {:?}\n", b.terminator()));
            }
            out.push_str(&format!("merged: {:?}\n", view.merged_slots()));
        }
        canonicalize_static_regions(&out)
    }
    let first = stream(&compile_to_lir(CAPTURE_CELL_SHAPE));
    for round in 0..8 {
        let again = stream(&compile_to_lir(CAPTURE_CELL_SHAPE));
        assert_eq!(
            first, again,
            "round {round}: lowering the same source produced different \
             instruction streams — release order depends on hash iteration",
        );
    }
}
