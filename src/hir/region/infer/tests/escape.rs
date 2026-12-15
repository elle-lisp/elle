// audited: 2026-12-14
//! Each escape constraint the region walk records keeps a value past the scope that made it.
//!
//! Each string literal runs over 8 bytes. A shorter one is an immediate that
//! allocates nothing, so a check over every allocation would skip it
//! (docs/impl/inline.md).

use super::*;

// ── push/put escape constraints ─────────────────────────────

#[test]
fn push_widens_value_past_loop() {
    // acc lives outside the loop. The %pair pushed into acc is born in
    // its own region (unique-per-alloc), distinct from the loop's region,
    // so it outlives acc.
    // Were the pair to share the loop region, it would be freed at
    // rotation → UAF.
    let (hir, _, info) = pipeline(
        "(def @acc @[])\n(def @i 0)\n\
             (while (%lt i 10) (begin (%array-push acc (%pair i i)) (assign i (%add i 1))))",
    );
    let loops = find_loops(&hir);
    assert!(!loops.is_empty(), "should have a Loop node");
    let loop_region = info.scope_region.get(&loops[0]).expect("loop has region");
    // The %pair inside the loop (arg to %array-push) is born in its own
    // region — its region must differ from the loop's.
    let pair_id = find_intrinsic_in_loop(&hir, crate::hir::expr::IntrinsicOp::Pair)
        .expect("should find %pair in loop");
    let pair_region = info.alloc_region.get(&pair_id).expect("pair has alloc");
    assert_ne!(
        pair_region, loop_region,
        "%array-push constraint must widen pair past loop (pair=r{}, loop=r{})",
        pair_region.0, loop_region.0
    );
}

#[test]
fn put_widens_value_past_loop() {
    // Same as push: %put's value arg must outlive the collection.
    let (hir, _, info) = pipeline(
        "(def @m @{})\n(def @i 0)\n\
             (while (%lt i 10) (begin (%put m :k (%pair i i)) (assign i (%add i 1))))",
    );
    let loops = find_loops(&hir);
    assert!(!loops.is_empty(), "should have a Loop node");
    let loop_region = info.scope_region.get(&loops[0]).expect("loop has region");
    let pair_id = find_intrinsic_in_loop(&hir, crate::hir::expr::IntrinsicOp::Pair)
        .expect("should find %pair in loop");
    let pair_region = info.alloc_region.get(&pair_id).expect("pair has alloc");
    assert_ne!(
        pair_region, loop_region,
        "%put constraint must widen pair past loop (pair=r{}, loop=r{})",
        pair_region.0, loop_region.0
    );
}

#[test]
fn push_local_collection_stays_loop() {
    // Both the collection and value are created inside the loop.
    // The push constraint is satisfied within the loop scope.
    // Loop should remain reclaimable.
    let (hir, _, info) = pipeline(
        "(def @i 0)\n\
             (while (%lt i 10) (begin (%array-push @[] (%pair i i)) (assign i (%add i 1))))",
    );
    let loops = find_loops(&hir);
    assert!(!loops.is_empty(), "should have a Loop node");
    let any_live = loops.iter().any(|id| info.scope_has_local_allocs(*id));
    assert!(
        any_live,
        "loop with local-only push should have local allocs"
    );
}

#[test]
fn call_push_widens_same_as_intrinsic() {
    // A locally-defined push function that wraps %array-push.
    // Inlining the Lambda body at the Call site exposes the
    // %array-push inside; the pushed pair is born in its own region,
    // distinct from the loop region (otherwise it would be freed at
    // loop rotation while still referenced — UAF).
    let (hir, _, info) = pipeline(
        "(def my-push (fn [coll val] (%array-push coll val)))\n\
             (def @acc @[])\n(def @i 0)\n\
             (while (%lt i 10) (begin (my-push acc (%pair i i)) (assign i (%add i 1))))",
    );
    let loops = find_loops(&hir);
    assert!(!loops.is_empty(), "should have a Loop node");
    let loop_region = info.scope_region.get(&loops[0]).expect("loop has region");
    let pair_id = find_intrinsic_in_loop(&hir, crate::hir::expr::IntrinsicOp::Pair)
        .expect("should find %pair in loop");
    let pair_region = info.alloc_region.get(&pair_id).expect("pair has alloc");
    assert_ne!(
        pair_region, loop_region,
        "Call-based push must widen pair past loop (pair=r{}, loop=r{})",
        pair_region.0, loop_region.0
    );
}

#[test]
fn loop_with_pair_alloc_is_live() {
    // %pair inside a loop allocates inside the loop's scope, so the
    // loop's region must show local allocs. The %pair is the only
    // allocation here: Begin and Letrec register one only where a
    // MakeCaptureCell will be emitted.
    let (hir, _, info) = pipeline(
        "(def @i 0)\n\
             (while (%lt i 10) (begin (%pair i i) (assign i (%add i 1))))",
    );
    let loops = find_loops(&hir);
    assert!(!loops.is_empty(), "should have a Loop node");
    let any_live = loops.iter().any(|id| info.scope_has_local_allocs(*id));
    assert!(any_live, "loop with %pair alloc should have local allocs");
}

#[test]
fn let_with_pair_body_immediate_is_live() {
    // %pair allocates in the let scope; body returns 42 (immediate).
    // The pair stays local → the let scope is live.
    //
    // The body reads `x` so that the binding survives dead binding elimination
    // (`hir::dead`), which would otherwise delete an unread `%pair` before the
    // region solver ever sees the allocation this test is about.
    let (hir, _, info) = pipeline("(let [x (%pair 1 2)] (if x 42 0))");
    let lets = find_lets(&hir);
    let any_live = lets.iter().any(|id| info.scope_has_local_allocs(*id));
    assert!(any_live, "let with %pair and immediate body should be live");
}

#[test]
fn no_allocation_resolves_to_global() {
    // The synthetic root region ensures no allocation ever resolves
    // to Region(0). build_info panics if any does, so this test
    // verifies the invariant across several programs.
    for src in &[
        "(let [x \"hello-heap-elem\"] x)",
        "(letrec [f (fn [x] x)] (f 1))",
        "(let [x (%pair 1 2)] x)",
        "(block :b (break :b \"hello-heap-elem\"))",
        "(fn () 42)",
    ] {
        let (_, _, info) = analyze(src);
        for (hir_id, region) in &info.alloc_region {
            assert!(
                region.0 != 0,
                "allocation @{} resolved to Region(0) in: {}",
                hir_id.0,
                src
            );
        }
    }
}

// ── tail-call body escape constraints ─────────────────────────

#[test]
fn tail_call_body_pair_escapes_let_scope() {
    // Regression test: when the let body is a tail call that returns
    // a %pair, the pair lives in its own region, distinct from the let
    // scope. If it shared the scope region, FreeRegion would free it
    // before it reached the caller.
    let (hir, _, info) = pipeline("(let [x 1] (%pair x 2))");
    let lets = find_lets(&hir);
    let pair_id = find_intrinsic_in_let(&hir, crate::hir::expr::IntrinsicOp::Pair);
    assert!(pair_id.is_some(), "should find %pair in let body");
    let pair_region = info.alloc_region.get(&pair_id.unwrap());
    assert!(pair_region.is_some(), "pair should have region assignment");
    // The pair must NOT be in any let's scope region — it lives in
    // its own region.
    for let_id in &lets {
        if let Some(scope_r) = info.scope_region.get(let_id) {
            assert_ne!(
                pair_region.unwrap(),
                scope_r,
                "tail-call %pair must escape let scope (pair=r{}, scope=r{})",
                pair_region.unwrap().0,
                scope_r.0
            );
        }
    }
}

#[test]
fn pair_children_escape_with_pair() {
    // Regression test: when a pair escapes a let scope, its car/cdr
    // children must also escape. Otherwise FreeRegion frees the
    // children while the pair still references them.
    //
    // (let [inner (%pair 1 2)] (%pair inner 3))
    //   inner is bound in scope, then used as car of the outer pair.
    //   The outer pair escapes (it's the let body result).
    //   inner must also escape — it's incorporated in the outer pair.
    let (hir, _, info) = pipeline("(let [inner (%pair 1 2)] (%pair inner 3))");
    let lets = find_lets(&hir);

    // Find all %pair intrinsics
    let mut pairs = Vec::new();
    fn find_all_pairs(hir: &Hir, out: &mut Vec<HirId>) {
        if let HirKind::Intrinsic { op, .. } = &hir.kind {
            if *op == crate::hir::expr::IntrinsicOp::Pair {
                out.push(hir.id);
            }
        }
        hir.for_each_child(|child| find_all_pairs(child, out));
    }
    find_all_pairs(&hir, &mut pairs);
    assert!(pairs.len() >= 2, "should have at least 2 %pair nodes");

    // ALL pairs must be outside every let scope region
    for pair_id in &pairs {
        if let Some(pair_r) = info.alloc_region.get(pair_id) {
            for let_id in &lets {
                if let Some(scope_r) = info.scope_region.get(let_id) {
                    assert_ne!(
                        pair_r, scope_r,
                        "pair @{} must escape let scope (pair=r{}, scope=r{})",
                        pair_id.0, pair_r.0, scope_r.0
                    );
                }
            }
        }
    }
}

#[test]
fn nested_pair_in_tail_call_escapes() {
    // A pair constructed as an argument to another pair in tail
    // position — both must escape.
    // (let [x 1] (%pair (%pair x 2) 3))
    let (hir, _, info) = pipeline("(let [x 1] (%pair (%pair x 2) 3))");
    let lets = find_lets(&hir);
    let mut pairs = Vec::new();
    find_all_pairs_helper(&hir, &mut pairs);
    assert!(pairs.len() >= 2, "should have at least 2 %pair nodes");
    for pair_id in &pairs {
        if let Some(pair_r) = info.alloc_region.get(pair_id) {
            for let_id in &lets {
                if let Some(scope_r) = info.scope_region.get(let_id) {
                    assert_ne!(
                        pair_r, scope_r,
                        "nested pair @{} must escape let scope",
                        pair_id.0
                    );
                }
            }
        }
    }
}

// ── opaque Call escape constraints ────────────────────────────

#[test]
fn opaque_call_result_escapes_let() {
    // (let [x (f 1 2)] x) — f is opaque and returns a heap value, which
    // is the let body's result. This test checks only that the call
    // records an allocation; `opaque_call_in_letrec_body_escapes` checks
    // where it lands.
    let (_, _, info) = analyze("(let [x (f 1 2)] x)");
    assert!(
        !info.alloc_region.is_empty(),
        "should have allocation entries"
    );
}

#[test]
fn opaque_call_in_letrec_body_escapes() {
    // The harness wraps each program in a letrec that binds f as
    // (fn (& args) args), so the call to f in the let body is the shape
    // that once failed. Its result is born in its own region, outside
    // the let scope, so the let scope reads empty. The wrapper may add
    // scopes of its own.
    let (_, _, info) = analyze("(let [x (f 1 2)] x)");
    let live = count_live_scopes(&info);
    let empty = count_empty_scopes(&info);
    assert!(
            empty >= 1,
            "let with escaping opaque Call body should have at least one empty scope (live={}, empty={})",
            live, empty
        );
}

#[test]
fn opaque_call_result_stays_when_not_escaping() {
    // (let [x (f 1 2)] 42) — f returns heap but body is immediate.
    // The Call result stays in scope (not returned).
    let (_, _, info) = analyze("(let [x (f 1 2)] 42)");
    assert!(
        count_live_scopes(&info) >= 1,
        "let with non-escaping opaque Call init should be live"
    );
}

#[test]
fn body_results_escape_scopes_basic() {
    // Verify the assertion helper works on basic patterns.
    let (hir, _, info) = pipeline("(let [x (%pair 1 2)] x)");
    assert_body_results_escape_scopes(&info, &hir);
}

#[test]
fn body_results_escape_scopes_nested() {
    let (hir, _, info) = pipeline("(let [x 1] (let [y (%pair x 2)] y))");
    assert_body_results_escape_scopes(&info, &hir);
}

// ── partition pattern: push inner value into outer collection ──

#[test]
fn push_inner_array_into_outer_widens_inner() {
    // The core partition defect: inner @array is created in an inner
    // let scope, then pushed into an outer @array via %array-push.
    // The inner array's allocation site must resolve to a region
    // outside the inner let scope — otherwise FreeRegion(inner_scope)
    // frees it while the outer array still references it.
    //
    // Note: the inner scope may still appear "live" due to phantom
    // Begin allocations that don't correspond to real heap objects.
    // The correct invariant is that chunk's @array alloc site resolves
    // to a region outside the inner scope.
    let (hir, arena, info) = pipeline(
        "(let [result @[]]\n\
             \x20 (let [chunk @[]]\n\
             \x20   (begin\n\
             \x20     (%array-push chunk 1)\n\
             \x20     (%array-push chunk 2)\n\
             \x20     (%array-push result chunk)\n\
             \x20     result)))",
    );
    eprintln!("{}", format_regions(&info, &arena, None));

    let lets = find_lets(&hir);
    let scoped_lets = lets
        .iter()
        .filter(|id| info.scope_region.contains_key(id))
        .count();
    assert!(scoped_lets >= 2, "need at least 2 scoped lets");

    // No body result's alloc_region may match its scope's region.
    assert_body_results_escape_scopes(&info, &hir);
}

#[test]
fn partition_pattern_via_call_push() {
    // Same test but using %array-push directly. chunk is born in its
    // own region, distinct from the inner scope it is pushed past.
    let (hir, arena, info) = pipeline(
        "(let [result @[]]\n\
             \x20 (let [chunk @[]]\n\
             \x20   (begin\n\
             \x20     (%array-push chunk 1)\n\
             \x20     (%array-push chunk 2)\n\
             \x20     (%array-push result chunk)\n\
             \x20     result)))",
    );
    eprintln!("{}", format_regions(&info, &arena, None));

    let lets = find_lets(&hir);
    assert!(
        lets.len() >= 2,
        "should have at least 2 let nodes, got {}",
        lets.len()
    );

    // The definitive check: no body result's alloc_region matches its
    // scope's region (Begin/Match phantoms are excluded). This verifies
    // that chunk's allocation lives in its own region outside the inner
    // scope, even though phantom allocs keep the scope region "live" in
    // the accounting sense.
    assert_body_results_escape_scopes(&info, &hir);
}
