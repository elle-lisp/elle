// audited: 2026-12-01
//! Capture cells: when a scope mints one, what a cell contains, and where its release lands.
//!
//! docs/impl/region/cells.md
//! docs/impl/region/adopt.md
//!
//! `frameheld` pins the frame-held projection of a forward cell, and `envcell`
//! the env cell a `letrec` binding takes inside a lambda.

use super::*;

mod envcell;
mod frameheld;

// ── A scope mints a cell region only where the lowerer emits MakeCaptureCell ──
//
// The Begin and Letrec walkers mint one region per COMPILED capture cell, from
// the same `compiled_forward_cell` predicate `lower_begin` and `lower_letrec`
// read. A region minted where the lowerer emits no cell is a phantom: its
// `DecrefRegion` names a region the runtime never created, and the debug_assert
// in `regionstore.decref` catches it.
//
// The trap: functionalize's synthetic phi-merge let introduces a Begin
// wrapper. When a `var` is never captured, neither that wrapper nor the
// file-scope Letrec has a captured binding, so an unconditional mint makes a
// phantom for each.

#[test]
fn begin_with_no_captured_binding_has_no_alloc_region() {
    // The `let` body is a Begin at top level (a top-level `do` splices into
    // the file, docs/bindings.md). The var x is never captured by a closure,
    // so `needs_capture()` is false for every binding reachable from any
    // Begin in this tree. The lowerer will not emit MakeCaptureCell for any
    // Begin here; the regions walker must not assign an alloc_region to any
    // Begin.
    let (hir, _arena, info) =
        pipeline("(let [] (var x 0) (if true (assign x 42) (assign x 99)) x)");
    let begins = find_begins(&hir);
    assert!(
        !begins.is_empty(),
        "expected at least one Begin in the functionalized HIR"
    );
    for begin_id in &begins {
        assert!(
            !info.alloc_region.contains_key(begin_id),
            "Begin @{} should not have an alloc_region — no reachable binding needs_capture",
            begin_id.0
        );
    }
}

#[test]
fn letrec_with_no_captured_binding_has_no_alloc_region() {
    // The same program at file level, checking the Letrec: the `do` splices
    // into the synthetic `(letrec [__file_expr_0 ...] __file_expr_0)` that
    // `compile_file_to_fhir` builds, which has no captured binding either.
    // The lowerer emits MakeCaptureCell only for a letrec binding that takes
    // a compiled forward cell (`compiled_forward_cell`).
    let (hir, arena, info) = pipeline("(do (var x 0) (if true (assign x 42) (assign x 99)) x)");
    fn check(h: &Hir, arena: &BindingArena, info: &RegionInfo) {
        if let HirKind::Letrec { bindings, .. } = &h.kind {
            let any_captured = bindings.iter().any(|(b, _)| arena.get(*b).needs_capture());
            if !any_captured {
                assert!(
                    !info.alloc_region.contains_key(&h.id),
                    "Letrec @{} should not have an alloc_region — no binding needs_capture",
                    h.id.0
                );
            }
        }
        h.for_each_child(|c| check(c, arena, info));
    }
    check(&hir, &arena, &info);
}

#[test]
fn begin_with_captured_define_has_cell_regions() {
    // Positive: when a Begin contains a Define for a binding that IS
    // captured by a nested lambda, the lowerer DOES emit MakeCaptureCell;
    // the regions walker must mint a cell region for it under the Begin.
    // `var x` (mutable) + `(fn () x)` (captures x) makes `needs_capture()`
    // true for x. The `let` body is the Begin; a top-level `do` would splice
    // into the file (docs/bindings.md).
    let (hir, _arena, info) = pipeline("(let [] (var x 0) (def f (fn () x)) (assign x 1) (f))");
    let begins = find_begins(&hir);
    assert!(!begins.is_empty(), "expected at least one Begin");
    // Per-cell regions live in `begin_cell_regions` (one region PER captured
    // binding: one allocation execution per slot between drops,
    // docs/impl/region/model.md).
    let any_cells = begins.iter().any(|id| {
        info.begin_cell_regions
            .get(id)
            .is_some_and(|v| !v.is_empty())
    });
    assert!(
        any_cells,
        "at least one Begin must register begin_cell_regions — a captured Define is present"
    );
}

#[test]
fn walk_records_cell_contains_content_for_compiled_letrec_cell() {
    // A local letrec forward-reference cell holds its closure by a compiled
    // `MakeCaptureCell` (`leaf`, captured by `drive` before its initializer runs). The
    // walk must record `cell ⊇ content` in `containment_edges`, keyed at the letrec's
    // scope id, so external uniqueness sees the CELL as the container of the closure.
    // The uncounted cell store is otherwise invisible to the scan.
    //
    // Counter-factual: with no such edge the content region is a free-standing top
    // container the scan cannot bound through its cell.
    let src = "(defn build [n] \
                 (letrec [drive (fn [m] (numeric!) (if (%le m 0) 0 (begin (leaf m) (drive (%sub m 1))))) \
                          leaf (fn [m] m)] \
                   (drive n)))";
    let (_hir, _arena, info) = pipeline(src);
    // At least one compiled cell exists (the `leaf` forward cell).
    let cells: Vec<(HirId, Binding, Region)> = info
        .begin_cell_regions
        .iter()
        .flat_map(|(&scope, v)| v.iter().map(move |&(b, r)| (scope, b, r)))
        .collect();
    assert!(
        !cells.is_empty(),
        "shape must mint at least one compiled capture cell (the leaf forward cell); \
         begin_cell_regions={:?}",
        info.begin_cell_regions,
    );
    // Every compiled cell's content is recorded contained in the cell.
    for (scope, b, cell_r) in cells {
        let contents = info
            .binding_source_regions
            .get(&b)
            .cloned()
            .unwrap_or_default();
        for content_r in contents {
            if content_r == cell_r {
                continue;
            }
            assert!(
                info.containment_edges.contains(&(scope, content_r, cell_r)),
                "cell r{} (binding {:?}) must contain its content r{} via a containment \
                 edge keyed at the scope @{}; containment_edges={:?}",
                cell_r.0,
                b,
                content_r.0,
                scope.0,
                info.containment_edges,
            );
        }
    }
}

#[test]
fn walk_records_no_cell_content_for_populate_env_route() {
    // An in-lambda captured MUTABLE local goes through the runtime `populate_env` env
    // cell (`StoreCapture`), not a compiled `MakeCaptureCell` — a phantom region the
    // runtime env owns. It mints NO `begin_cell_regions` entry, so the walk records NO
    // `cell ⊇ content` edge for it, and the env cell stays a borrow.
    let src = "(defn mk [] (let [@x (%pair 1 2)] (fn [] x)))";
    let (_hir, _arena, info) = pipeline(src);
    // No compiled cell is minted for the env-cell route.
    assert!(
        info.begin_cell_regions.values().all(|v| v.is_empty()),
        "an in-lambda captured mutable local must NOT mint a compiled cell (populate_env \
         route); begin_cell_regions={:?}",
        info.begin_cell_regions,
    );
    // ...and no cell⊇content edge targets an env-cell phantom (a cell_release_region).
    for &(_, _, dst) in &info.containment_edges {
        assert!(
            !info.cell_release_regions.contains(&dst),
            "no cell⊇content edge may target an env-cell phantom r{} (the populate_env \
             route stays a borrow); containment_edges={:?}",
            dst.0,
            info.containment_edges,
        );
    }
}

#[test]
fn capture_edge_points_at_cell_region_not_content() {
    // The re-pointed capture edge. `drive` captures the letrec forward binding
    // `leaf` before its initializer runs, so `leaf` is a compiled `MakeCaptureCell`. The
    // capture records NO `cross_region_refs` edge, so `capture_containment_edges`
    // re-derives it, and it must point at the CELL region, not `leaf`'s content.
    // Paired with the walk's `cell ⊇ content` edge, external uniqueness then sees the
    // true chain `closure ⊇ cell ⊇ content`. The emit realizes its `closure ⊇ cell`
    // half with `AdoptCellRegion`.
    //
    // Counter-factual: resolving a capture through `binding_source_regions[leaf]` —
    // the CONTENT region — reads the edge `closure ⊇ content`, skipping the cell
    // entirely and leaving the forest unable to bound the content through its cell.
    let (_hir, _arena, info, edges) = capture_edges(
        "(defn build [n] \
           (letrec [drive (fn [m] (leaf m)) \
                    leaf (fn [m] m)] \
             (begin (drive n) 0)))",
    );
    // The sole compiled cell is `leaf`'s forward cell.
    let cells: Vec<(Binding, Region)> = info
        .begin_cell_regions
        .values()
        .flatten()
        .copied()
        .collect();
    assert_eq!(
        cells.len(),
        1,
        "shape must mint exactly one compiled cell (leaf's forward cell); got {cells:?}",
    );
    let (leaf_binding, cell_r) = cells[0];
    // Its content region, read off the `(site, content, cell)` walk edge. No capture
    // edge may point here.
    let content_r = info
        .containment_edges
        .iter()
        .find(|&&(_, _, cell)| cell == cell_r)
        .map(|&(_, content, _)| content)
        .expect("the cell must carry a `cell ⊇ content` edge");
    // The re-point resolves the cell through `single_cell_region_of`, the same gate the
    // lowerer uses — so analysis and emit name the same cell.
    assert_eq!(
        info.single_cell_region_of(leaf_binding),
        Some(cell_r),
        "single_cell_region_of(leaf) must name the sole compiled cell r{}",
        cell_r.0,
    );
    // The capture edge points at the CELL (r{cell_r}), for some capturing closure.
    let cell_edges: Vec<(HirId, Region, Region)> = edges
        .iter()
        .copied()
        .filter(|&(_, src, _)| src == cell_r)
        .collect();
    assert!(
        !cell_edges.is_empty(),
        "capture_containment_edges must carry a `closure ⊇ cell` edge for the cell r{} \
         (the capturing closure is `drive`); edges={edges:?}",
        cell_r.0,
    );
    // ...and NEVER at the content region.
    assert!(
        !edges.iter().any(|&(_, src, _)| src == content_r),
        "no capture edge may point at leaf's CONTENT region r{} — that is the invisible- \
         containment mis-pointing; edges={edges:?}",
        content_r.0,
    );
}

/// The captured `def` inside a lambda: a lambda in `p`'s own value captures it
/// before it holds a value, so `p` is env-celled, and the closure after it makes
/// the capture `p`'s last binding-use. Its init is a CALL, so the init owns a
/// `call_result` region whose release is value-routed THROUGH the cell
/// (`LoadCaptureRaw` + `DecrefValueRegion`, which unwraps the box).
const CAPTURED_DEF_IN_LAMBDA: &str = "((fn [] \
     (def p (f (fn [] p))) \
     (let [r (fn [] (g p))] :built)))";

/// The env-celled binding of `CAPTURED_DEF_IN_LAMBDA`: the `Define` under a
/// `Lambda` whose binding needs a capture cell.
fn captured_define_binding(hir: &Hir, arena: &BindingArena) -> Option<Binding> {
    fn walk(h: &Hir, arena: &BindingArena, in_lambda: bool) -> Option<Binding> {
        let inner = in_lambda || matches!(&h.kind, HirKind::Lambda { .. });
        if in_lambda {
            if let HirKind::Define { binding, .. } = &h.kind {
                if arena.get(*binding).needs_capture() {
                    return Some(*binding);
                }
            }
        }
        let mut found = None;
        h.for_each_child(|c| {
            if found.is_none() {
                found = walk(c, arena, inner);
            }
        });
        found
    }
    walk(hir, arena, false)
}

#[test]
fn a_cell_release_lands_at_or_after_the_release_routed_through_it() {
    // A value release routed through an env cell READS the cell's page: it
    // loads the box raw and `result_region_of` unwraps it to the content. The
    // cell's own `DecrefCellRegion` FREES that page. So the cell's release must
    // be placed at or after every such value release.
    //
    // The counter-factual this pins: both regions ride the binding's uses, so
    // the binding-chain extension gives them the same point. The VALUE region
    // then takes a second, later bound from its allocation site's last use (the
    // `def` form's own value flows out to the enclosing `let`). The phantom cell
    // placeholder has no allocation site to receive that bound. Without the
    // clamp the cell dies at the capture and the value release then unwraps a
    // reclaimed page.
    let (hir, arena, _symbols) = crate::hir::testkit::HirFixture::new()
        .stubs(crate::hir::testkit::STUBS_RETURNING_ARGS)
        .build(CAPTURED_DEF_IN_LAMBDA);
    let info = analyze_regions(&hir, &arena);
    let b =
        captured_define_binding(&hir, &arena).expect("expected a captured `def` inside the lambda");
    let regions = info
        .binding_source_regions
        .get(&b)
        .cloned()
        .unwrap_or_default();
    let cells: Vec<_> = regions
        .iter()
        .copied()
        .filter(|r| info.cell_release_regions.contains(r))
        .collect();
    let routed: Vec<_> = regions
        .iter()
        .copied()
        .filter(|r| info.call_result_regions.contains(r) && !info.cell_release_regions.contains(r))
        .collect();
    assert!(
        !cells.is_empty(),
        "the captured `def` must own an env-cell placeholder region; \
         binding_source_regions={regions:?} — if the walk changed, update the \
         shape so this test keeps biting",
    );
    assert!(
        !routed.is_empty(),
        "the captured `def`'s init must own a call-result region released \
         through the cell; binding_source_regions={regions:?} — if the walk \
         changed, update the shape so this test keeps biting",
    );
    let order = compute_order(&hir);
    let ord = |id: HirId| order.get(&id).copied().unwrap_or(0);
    for cell in &cells {
        let cell_dp = info.region_data[cell].decref_point;
        for value in &routed {
            let value_dp = info.region_data[value].decref_point;
            assert!(
                ord(cell_dp) >= ord(value_dp),
                "cell region r{} is released at @{} — BEFORE the value release \
                 of r{} at @{}, which unwraps that very cell. The box's free \
                 reclaims the page the unwrap reads.",
                cell.0,
                cell_dp.0,
                value.0,
                value_dp.0,
            );
        }
    }
}
