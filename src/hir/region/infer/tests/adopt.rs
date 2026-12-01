// audited: 2026-11-30
//! Pins adopt-edge emission: which Owned-subtree member each owner adopts, and where a
//! subtree is refused to Shared.
//!
//! docs/impl/region/adopt.md
//!
//! `region::infer::ownership::compute_adopt_edges` is the map the lowerer consumes, and
//! its doc defines what each pin checks: one `AdoptRegion(owner, member)` per non-root
//! member of an externally-unique Owned subtree, adopted by its actual parent. A
//! `%`-store is an opaque `Funnel` native call that records NO `cross_region_refs`
//! edge. Its containment reaches the walk as site-keyed funnel-recovered
//! `containment_edges`, so the store adopt is keyed at that funnel CALL site. A capture
//! member is keyed at its closure's Lambda.
//!
//! One submodule per question the map has to answer:
//!
//! - `structural` — the lifetime obligation, decided by post-dominance over the scope
//!   tree rather than by counting.
//! - `embed` — a `Fresh` native's embed declaration, which keeps an embedded capture out
//!   of the capturing closure's subtree.
//! - `view` — a container owns the `string` or `slice` view it holds, and the view's
//!   source stays out of its subtree.
//! - `cellroute` — a capture cell whose binding's release is routed through it.
//! - `subtrees` — which members a subtree contains when store, capture and deep nesting
//!   meet in one.
//! - `obligation` — a captured or stored member against the root's drop: admitted when
//!   the root dies last, refused when the member outlives it.
//! - `armdrop` — a member against the root's compensating release on a branch arm.
//! - `reads` — an opcode read out of a captured member, consumed after the root's drop.
//! - `captures` — what a closure may adopt: the suppress ⊆ adopt contract, the
//!   capture-cell clique, and the re-storable-cell gate.
//! - `siblings` — sibling closures over one captured value, rooted at the outer one.
//! - `alias` — two captures of one closure that name one region.
//! - `cuts` — the activation-owner cut, where a capture-back-edge cycle stops.
//! - `transfer` — the transferred-returned-subtree cut, where a returned cycle
//!   stops.

// Re-glob the parent's test imports so each submodule can `use super::*;` and
// so `super::ownership`, the only `super::IDENT` a test body names, resolves
// one level down (see the note in the parent `tests` module).
use super::*;

mod alias;
mod armdrop;
mod captures;
mod cellroute;
mod cuts;
mod embed;
mod obligation;
mod reads;
mod siblings;
mod structural;
mod subtrees;
mod transfer;
mod view;

/// The region of the first (outermost) `Lambda` node in `hir` — the closure region the
/// combined-shape probes capture into. (Each probe has exactly one closure.)
fn sole_closure_region(hir: &Hir, info: &RegionInfo) -> Region {
    fn first_lambda(h: &Hir, out: &mut Option<HirId>) {
        if matches!(&h.kind, HirKind::Lambda(_)) && out.is_none() {
            *out = Some(h.id);
        }
        h.for_each_child(|c| first_lambda(c, out));
    }
    let mut lam = None;
    first_lambda(hir, &mut lam);
    *info
        .alloc_region
        .get(&lam.expect("a Lambda node"))
        .expect("the closure has an alloc region")
}

/// Does the lambda whose `alloc_region` is `closure` capture a binding whose
/// source regions include `member`? That is, can `lower_lambda_expr` reload the
/// member's value (from a slot or the env) for the value-resolved adopt?
fn closure_captures_region(hir: &Hir, info: &RegionInfo, member: Region, closure: Region) -> bool {
    fn walk(h: &Hir, info: &RegionInfo, member: Region, closure: Region, found: &mut bool) {
        if let HirKind::Lambda(lambda) = &h.kind {
            if info.alloc_region.get(&h.id) == Some(&closure)
                && lambda.captures.iter().any(|c| {
                    info.binding_source_regions
                        .get(&c.binding)
                        .is_some_and(|rs| rs.contains(&member))
                })
            {
                *found = true;
            }
        }
        h.for_each_child(|c| walk(c, info, member, closure, found));
    }
    let mut found = false;
    walk(hir, info, member, closure, &mut found);
    found
}

/// The `(argument, result)` pairs of every embed edge whose argument is `arg`.
fn embeds_of(info: &RegionInfo, arg: Region) -> Vec<(Region, Region)> {
    info.embed_edges
        .iter()
        .filter(|&&(_, src, _)| src == arg)
        .map(|&(_, src, dst)| (src, dst))
        .collect()
}
