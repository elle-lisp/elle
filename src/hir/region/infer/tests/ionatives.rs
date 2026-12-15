// audited: 2026-12-14
//! What each io and fiber native declares, held to the hard edge and the fresh result the solver gives its call.
//!
//! A case's string argument runs over 8 bytes, so the call has a heap argument
//! to name: a shorter literal is an immediate (docs/impl/inline.md).
//!
//! docs/impl/region/effects.md

use super::*;

#[test]
fn io_yield_pass_tightenings_drop_the_mixed_hard_edge() {
    // The io and fiber natives (docs/impl/region/effects.md). Every primitive here
    // yields (`SIG_YIELD|SIG_IO`) or returns a signal, so the result-side
    // declaration ORACLE is exempt — it never panics on an over-claim. This
    // solver counterfactual is the guard instead:
    //
    //   * a tightened native must NOT be a `hard_edge_sites` member — only
    //     Mixed/Unknown insert one (the Mixed arm in
    //     walk/call.rs; docs/impl/region/effects.md). Every call below is single-heap-arg, so the
    //     clique edge set is already empty under both Mixed and the tightened
    //     effect — `hard_edge_sites`, NOT `edges_at_site`, is what distinguishes
    //     them.
    //   * its call-result region appears in `fresh_result_regions` IFF declared
    //     `Fresh` (the Fresh arm in walk/call.rs seeds the Owned candidate).
    //
    // The counter-factual is a `Mixed` declaration: it re-adds the hard edge and
    // drops the fresh marking. (The ≥2-heap-arg leak declarants port/write,
    // port/write-many and udp/send-to have their own edge-shape tests in declared.rs.)
    use crate::primitives::def::RegionEffect;
    let cases: &[(&str, &str, RegionEffect)] = &[
        // → Fresh: a buffer/port/struct pre-minted in the call's own region and
        //   filled in place, or a freshly-built array/value in that region.
        (
            "(port/read \"p-heap-elem\" 1)",
            "port/read",
            RegionEffect::Fresh,
        ),
        (
            "(port/read-line \"p-heap-elem\")",
            "port/read-line",
            RegionEffect::Fresh,
        ),
        (
            "(port/read-exact \"p-heap-elem\" 1)",
            "port/read-exact",
            RegionEffect::Fresh,
        ),
        (
            "(port/open \"f-heap-elem\" :read)",
            "port/open",
            RegionEffect::Fresh,
        ),
        (
            "(port/open-bytes \"f-heap-elem\" :read)",
            "port/open-bytes",
            RegionEffect::Fresh,
        ),
        (
            "(tcp/accept \"l-heap-elem\")",
            "tcp/accept",
            RegionEffect::Fresh,
        ),
        (
            "(tcp/connect-ip \"127.0.0.1\" 80)",
            "tcp/connect-ip",
            RegionEffect::Fresh,
        ),
        (
            "(unix/accept \"l-heap-elem\")",
            "unix/accept",
            RegionEffect::Fresh,
        ),
        (
            "(unix/connect \"p-heap-elem\")",
            "unix/connect",
            RegionEffect::Fresh,
        ),
        (
            "(udp/recv-from \"s-heap-elem\" 64)",
            "udp/recv-from",
            RegionEffect::Fresh,
        ),
        (
            "(chan/wait-ready \"c-heap-elem\")",
            "chan/wait-ready",
            RegionEffect::Fresh,
        ),
        (
            "(fiber/parent \"x-heap-elem\")",
            "fiber/parent",
            RegionEffect::Fresh,
        ),
        ("(io/wait \"b-heap-elem\")", "io/wait", RegionEffect::Fresh),
        // → Immediate: nil or int result.
        (
            "(port/flush \"p-heap-elem\")",
            "port/flush",
            RegionEffect::Immediate,
        ),
        (
            "(port/close \"p-heap-elem\")",
            "port/close",
            RegionEffect::Immediate,
        ),
        (
            "(port/seek \"p-heap-elem\" 0)",
            "port/seek",
            RegionEffect::Immediate,
        ),
        (
            "(port/tell \"p-heap-elem\")",
            "port/tell",
            RegionEffect::Immediate,
        ),
        (
            "(tcp/shutdown \"p-heap-elem\" :write)",
            "tcp/shutdown",
            RegionEffect::Immediate,
        ),
        (
            "(unix/shutdown \"p-heap-elem\" :write)",
            "unix/shutdown",
            RegionEffect::Immediate,
        ),
        ("(ev/sleep 1)", "ev/sleep", RegionEffect::Immediate),
        (
            "(ev/poll-fd 1 :read)",
            "ev/poll-fd",
            RegionEffect::Immediate,
        ),
        (
            "(subprocess/wait \"h-heap-elem\")",
            "subprocess/wait",
            RegionEffect::Immediate,
        ),
        // → Opaque: stores nothing, result minted at completion on the origin heap.
        (
            "(port/read-all \"p-heap-elem\")",
            "port/read-all",
            RegionEffect::Opaque,
        ),
        (
            "(sys/resolve \"h-heap-elem\")",
            "sys/resolve",
            RegionEffect::Opaque,
        ),
        (
            "(os/sig-next \"r-heap-elem\")",
            "os/sig-next",
            RegionEffect::Opaque,
        ),
        (
            "(watch-next \"w-heap-elem\")",
            "watch-next",
            RegionEffect::Opaque,
        ),
    ];
    for (src, prim, effect) in cases {
        let (hir, arena, _symbols, info) = analyze_with_class(src);
        let calls = find_calls_to_primitive(&hir, prim, &arena);
        assert_eq!(
            calls.len(),
            1,
            "expected exactly one ({} ...) call in {:?}",
            prim,
            src
        );
        let site = calls[0];
        assert!(
            !info.hard_edge_sites.contains(&site),
            "{} is declared {:?}, so its call site must NOT be a hard-edge site — \
             a Mixed declaration re-adds it (the spurious uncounted-store clique)",
            prim,
            effect,
        );
        let call_r = *info
            .alloc_region
            .get(&site)
            .unwrap_or_else(|| panic!("{} call must have a call-result region", prim));
        let is_fresh = info.fresh_result_regions.contains(&call_r);
        if matches!(effect, RegionEffect::Fresh) {
            assert!(
                is_fresh,
                "{} is declared Fresh, so its call-result region r{} must be in \
                 fresh_result_regions (the Owned candidate); a Mixed \
                 declaration drops it",
                prim, call_r.0,
            );
        } else {
            assert!(
                !is_fresh,
                "{} is declared {:?} (non-Fresh), so its call-result region r{} must \
                 NOT be in fresh_result_regions",
                prim, effect, call_r.0,
            );
        }
    }
}
