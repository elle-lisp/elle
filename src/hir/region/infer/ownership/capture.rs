// audited: 2026-11-30
//! The capture edges the ownership forest reads, and the closure regions the co-owned group cut refuses.
//!
//! docs/impl/region/adopt.md
//! docs/impl/region/letrec.md
//! docs/impl/region/owner.md

use super::super::*;
use rustc_hash::{FxHashMap, FxHashSet};

/// The capture facts the ownership passes read, from one walk of the HIR.
pub(in crate::hir::region::infer) struct CaptureEdges {
    /// The containment edges `(lambda_id, captured_region, closure_region)`.
    pub edges: Vec<(HirId, Region, Region)>,
    /// Each region two captures of one closure name with unequal sets of regions. The
    /// run decides which region holds such a capture's value, so no cut may own it
    /// (docs/impl/region/capturealias.md).
    pub unequal: FxHashSet<Region>,
}

/// Capture containment edges `(lambda_id, captured_region, closure_region)`: a
/// closure's region contains what it captures (`closure ⊇ captured`, the
/// orientation of `cross_region_refs`). `lambda_id` is the closure's HirId, the
/// construction site the lowerer keys a capture adopt at
/// (`RegionInfo::capture_adopt_edges`).
///
/// Capture records no `cross_region_refs` edge (see the `Lambda` arm of
/// `region::infer::walk`), so these edges are re-derived from the HIR. Only a
/// **live** captured region yields an edge, as `build_info` filters
/// `cross_region_refs`. A captured parameter resolves to a phantom region that owns
/// no allocation, which is a borrow the closure cannot own.
///
/// The edge follows how the captured binding is materialized:
///
/// - **By-value capture**: `closure ⊇ content`, at the binding's
///   `binding_source_regions`.
/// - **Prebound immutable letrec cell** (a compiled `MakeCaptureCell`): the closure
///   holds the cell, so the edge is `closure ⊇ cell`, at `single_cell_region_of`.
/// - **Re-storable cell** (`is_restorable_capture_cell`): no edge; the capture stays
///   a borrow.
/// - **`populate_env` env cell** (no compiled cell): no edge; the runtime env owns
///   the cell.
///
/// The same walk collects [`CaptureEdges::unequal`].
pub(in crate::hir::region::infer) fn capture_containment_edges(
    hir: &Hir,
    info: &RegionInfo,
    arena: &BindingArena,
) -> CaptureEdges {
    fn walk(h: &Hir, info: &RegionInfo, arena: &BindingArena, out: &mut CaptureEdges) {
        if let HirKind::Lambda(lambda) = &h.kind {
            if let Some(&closure_r) = info.alloc_region.get(&h.id) {
                let mut sets: Vec<Vec<Region>> = Vec::with_capacity(lambda.captures.len());
                for c in &lambda.captures {
                    let regions = captured_regions(c.binding, closure_r, info, arena);
                    out.edges
                        .extend(regions.iter().map(|&r| (h.id, r, closure_r)));
                    sets.push(regions);
                }
                if sets.len() >= 2 {
                    mark_unequal(&mut sets, &mut out.unequal);
                }
            }
        }
        h.for_each_child(|c| walk(c, info, arena, out));
    }
    let mut out = CaptureEdges {
        edges: Vec::new(),
        unequal: FxHashSet::default(),
    };
    walk(hir, info, arena, &mut out);
    out
}

/// The live regions one capture of the closure in `closure_r` contains, by how its
/// binding is materialized (the list on [`capture_containment_edges`]).
fn captured_regions(
    b: Binding,
    closure_r: Region,
    info: &RegionInfo,
    arena: &BindingArena,
) -> Vec<Region> {
    let owns = |r: Region| r != closure_r && info.live_regions.contains(&r);
    let bi = arena.get(b);
    // A re-storable cell's content lives only until the next rebind, shorter than
    // the cell, so the capture takes no owner edge.
    if bi.is_restorable_capture_cell() {
        return Vec::new();
    }
    if bi.needs_capture() {
        // A prebound immutable letrec cell: point the edge at the cell.
        // `single_cell_region_of` yields `None` for a `populate_env` route or a
        // binding with several cells, which stays a borrow. The lowerer applies the
        // same test, so its `AdoptCellRegion` names the same cell.
        return info
            .single_cell_region_of(b)
            .filter(|&r| owns(r))
            .into_iter()
            .collect();
    }
    // A by-value capture: `closure ⊇ content`, pointed at the content.
    info.binding_source_regions
        .get(&b)
        .map(|rs| rs.iter().copied().filter(|&r| owns(r)).collect())
        .unwrap_or_default()
}

/// Add to `unequal` each region two of one closure's capture `sets` both hold, where
/// the two sets differ. Each set is compared with the first set that holds the region.
fn mark_unequal(sets: &mut [Vec<Region>], unequal: &mut FxHashSet<Region>) {
    for s in sets.iter_mut() {
        s.sort_by_key(|r| r.0);
        s.dedup();
    }
    let mut first: FxHashMap<Region, usize> = FxHashMap::default();
    for (i, s) in sets.iter().enumerate() {
        for &r in s {
            match first.get(&r) {
                Some(&j) if sets[j] != *s => {
                    unequal.insert(r);
                }
                Some(_) => {}
                None => {
                    first.insert(r, i);
                }
            }
        }
    }
}

/// Regions that hold a **closure** (a `Lambda`'s `alloc_region`), which
/// `compute_owned_region_groups` refuses. The co-owned group cut owns store-only
/// cycles, and a cycle with a closure in it belongs to another mechanism:
///
/// - A **`letrec` closure clique** (a forward cell holds a closure, and sibling
///   closures capture the cell) belongs to the closure-cycle merge
///   (`region::infer::merge`), which runs first. A clique the merge refuses is refused
///   here too. The group free resolves each member with `result_region_of`, which
///   unwraps a `CaptureCell` to its content, so it cannot name a cell's own region.
/// - A **capture-back-edge SCC** (a container captured by a closure it holds) belongs
///   to the activation cut (`compute_activation_adopts`).
///
/// A non-cyclic local capture clique `closure ⊇ cell ⊇ content` never reaches the
/// group cut; the rooted-subtree cut (`compute_owned_subtrees`) owns it.
pub(super) fn closure_regions(hir: &Hir, info: &RegionInfo) -> FxHashSet<Region> {
    fn walk(h: &Hir, info: &RegionInfo, out: &mut FxHashSet<Region>) {
        if matches!(h.kind, HirKind::Lambda(_)) {
            if let Some(&r) = info.alloc_region.get(&h.id) {
                out.insert(r);
            }
        }
        h.for_each_child(|c| walk(c, info, out));
    }
    let mut out = FxHashSet::default();
    walk(hir, info, &mut out);
    out
}
