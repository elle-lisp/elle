// audited: 2026-11-30
//! A loop's lowering: no region slot its instructions do not name, and a cell on each pass for a captured binding the loop binds.
//!
//! docs/impl/lir.md

use super::*;

/// The id of every `loop` node in `hir`.
fn loop_ids(hir: &Hir) -> Vec<HirId> {
    fn go(h: &Hir, out: &mut Vec<HirId>) {
        if matches!(h.kind, HirKind::Loop { .. }) {
            out.push(h.id);
        }
        h.for_each_child(|c| go(c, out));
    }
    let mut out = Vec::new();
    go(hir, &mut out);
    out
}

/// Each `while` stands in the entry function, whose slots the lowerer still
/// holds once it is done, and becomes a `loop` whose body allocates, so the
/// loop's scope has a region.
///
/// The counter-factual: the loop lowering asked for its scope's slot and
/// discarded it, which minted a table entry no instruction names.
#[test]
fn a_loop_scope_claims_no_slot_its_instructions_do_not_name() {
    let shapes = [
        "(while (cond_var) (%first (%pair 1 nil)))",
        "(begin (var i 0) \
                (while (%lt i 3) (%first (%pair i nil)) (assign i (%add i 1))) i)",
    ];
    for source in shapes {
        let (mut lowerer, hir) = make_lowerer(source);
        let loops = loop_ids(&hir);
        assert!(!loops.is_empty(), "no loop in {source}");
        let module = lowerer.lower(&hir).expect("lower");
        let named = named_slots(&module);
        for id in loops {
            let info = &lowerer.region_info;
            let region = info.scope_region.get(&id);
            assert!(
                region.is_some() && info.scope_has_local_allocs(id),
                "the loop in {source} has no scope region that allocates",
            );
            let root = info.merged_root(*region.expect("checked above"));
            if let Some(slot) = lowerer.region_to_table.get(&root) {
                assert!(
                    named.contains(&slot.get()),
                    "the loop's scope holds slot {}, which no instruction names; \
                     named {named:?}; source {source}",
                    slot.get(),
                );
            }
        }
    }
}

/// Inside a function, a captured binding a loop binds lives in a compiled
/// cell on the stack, which its binder mints on each pass
/// (docs/impl/region/cells.md). No local of the function takes an env cell.
///
/// The counter-factual: the binding takes the env cell `populate_env` mints
/// once per call, and the closures of two passes share it.
#[test]
fn a_captured_binding_a_loop_binds_holds_its_cell_on_the_stack() {
    let shapes = [
        "(fn [] (var i 0) \
           (while (%lt i 2) \
             (let [@n i] (fn [] (assign n (%add n 1)) n)) \
             (assign i (%add i 1))) \
           i)",
        "(fn [] (var i 0) \
           (while (%lt i 2) \
             (var n i) \
             (fn [] (assign n (%add n 1)) n) \
             (assign i (%add i 1))) \
           i)",
    ];
    for source in shapes {
        let module = compile_to_lir(source);
        for func in functions(&module) {
            assert!(
                func.view().capture_locals_mask().is_empty(),
                "no local takes an env cell: {source}",
            );
        }
        let cells = count_in_module(&module, |i| matches!(i, InstrRef::MakeCaptureCell { .. }));
        assert_eq!(cells, 1, "the binder mints `n`'s cell: {source}");
    }
}
