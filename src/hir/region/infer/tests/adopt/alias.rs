// audited: 2026-11-30
//! Two captures of one closure that name one region: one adopt edge when they name equal regions, a refusal when not.
//!
//! docs/impl/region/capturealias.md

use super::*;

/// The source regions of each capture of the one closure in `hir` that captures two
/// bindings or more.
fn capture_sets(hir: &Hir, info: &RegionInfo) -> Vec<Vec<Region>> {
    fn walk(h: &Hir, info: &RegionInfo, out: &mut Option<Vec<Vec<Region>>>) {
        if let HirKind::Lambda(lambda) = &h.kind {
            if lambda.captures.len() >= 2 && out.is_none() {
                *out = Some(
                    lambda
                        .captures
                        .iter()
                        .map(|c| {
                            let mut rs: Vec<Region> = info
                                .binding_source_regions
                                .get(&c.binding)
                                .map(|s| s.to_vec())
                                .unwrap_or_default();
                            rs.sort_by_key(|r| r.0);
                            rs
                        })
                        .collect(),
                );
            }
        }
        h.for_each_child(|c| walk(c, info, out));
    }
    let mut out = None;
    walk(hir, info, &mut out);
    out.expect("a closure that captures two bindings")
}

/// `b` is bound to `a`, so the closure's two captures name one region. That region
/// takes one adopt edge, keyed at the closure, and the lowerer meets it at both
/// captures.
#[test]
fn two_captures_of_one_value_take_one_adopt_edge() {
    let (hir, info, edges) = adopt_edges(
        "(begin (let [a (@array) b a] \
                  ((fn [] (begin (%array-push a 1) (length b))))) \
                nil)",
    );
    let sets = capture_sets(&hir, &info);
    assert!(
        sets.len() == 2 && !sets[0].is_empty() && sets[0] == sets[1],
        "precondition: the two captures name equal regions; got {sets:?}",
    );
    let adopts: Vec<(Region, Region)> = edges.capture.values().flatten().copied().collect();
    assert_eq!(
        adopts.len(),
        1,
        "the shared region takes one adopt edge; got {adopts:?}",
    );
    assert!(
        sets[0].contains(&adopts[0].0),
        "the adopt names the region both captures hold; got {adopts:?}, sets {sets:?}",
    );
}

/// `b` is bound to `a` or to a fresh array, so its capture names the region of `a`
/// and a fresh region. Only the run decides which holds `b`, so the region the two
/// captures share is never ownable, and no adopt names a region of either capture.
///
/// Counter-factual: the subtree admits, and the lowerer adopts at both captures. On
/// the path where `b` holds `a`, the second adopt meets a region already owned.
#[test]
fn captures_naming_unequal_regions_refuse_the_subtree() {
    let (hir, info, edges) = adopt_edges(
        "(begin (let [a (@array) b (if (%lt (length a) 1) a (@array))] \
                  ((fn [] (begin (%array-push a 1) (length b))))) \
                nil)",
    );
    let sets = capture_sets(&hir, &info);
    assert!(
        sets.len() == 2 && sets[0] != sets[1] && sets[0].iter().any(|r| sets[1].contains(r)),
        "precondition: the two captures name unequal regions that share one; got {sets:?}",
    );
    let adopted: Vec<Region> = edges
        .capture
        .values()
        .chain(edges.store.values())
        .flatten()
        .map(|&(member, _)| member)
        .collect();
    assert!(
        !adopted
            .iter()
            .any(|r| sets.iter().flatten().any(|s| s == r)),
        "no adopt names a region of either capture; adopted {adopted:?}, sets {sets:?}",
    );
}
