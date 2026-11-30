// audited: 2026-11-29
//! A binder claims a slot for its scope only when a tail call releases it, so a slot the scope's region holds is one an instruction names.
//!
//! docs/impl/lir.md

use super::*;
use crate::hir::region::RegionInfo;

/// The id of every `let` and `letrec` node in `hir` whose scope allocates and
/// whose body is not a tail call.
fn scoped_binder_ids(hir: &Hir, info: &RegionInfo) -> Vec<HirId> {
    fn go(h: &Hir, info: &RegionInfo, out: &mut Vec<HirId>) {
        if let HirKind::Let { body, .. } | HirKind::Letrec { body, .. } = &h.kind {
            if info.scope_has_local_allocs(h.id) && !Lowerer::body_is_tail_call(body) {
                out.push(h.id);
            }
        }
        h.for_each_child(|c| go(c, info, out));
    }
    let mut out = Vec::new();
    go(hir, info, &mut out);
    out
}

/// Each binder stands at top level, in the entry function, whose slots the
/// lowerer still holds once it is done. Its body allocates and is not a tail
/// call, so the scope has a region that no tail call releases.
///
/// The counter-factual: the binder lowering asked for its scope's slot on
/// every path and used it only on the tail-call path. Elsewhere the request
/// minted a table entry no instruction names.
#[test]
fn a_binder_scope_claims_no_slot_its_instructions_do_not_name() {
    let shapes = [
        "(let [x (%pair 1 nil)] (%first (%pair x nil)))",
        "(letrec [x (%pair 1 nil)] (%first (%pair x nil)))",
    ];
    for source in shapes {
        let (mut lowerer, hir) = make_lowerer(source);
        let binders = scoped_binder_ids(&hir, &lowerer.region_info);
        assert!(!binders.is_empty(), "no scoped binder in {source}");
        let module = lowerer.lower(&hir).expect("lower");
        let named = named_slots(&module);
        for id in binders {
            let info = &lowerer.region_info;
            let region = info
                .scope_region
                .get(&id)
                .expect("a scope that allocates has a region");
            let root = info.merged_root(*region);
            if let Some(slot) = lowerer.region_to_table.get(&root) {
                assert!(
                    named.contains(&slot.get()),
                    "the binder's scope holds slot {}, which no instruction names; \
                     named {named:?}; source {source}",
                    slot.get(),
                );
            }
        }
    }
}
