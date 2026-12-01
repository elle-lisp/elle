// audited: 2026-12-01
//! A loop's lowering: no region slot its instructions do not name, and a cell on each pass for a captured binding the loop binds.
//!
//! docs/impl/lir.md
//! docs/impl/region/breakpoint.md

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

/// How many `DecrefRegion`s name the slot of the one compiled cell `source`
/// mints.
fn cell_releases(source: &str) -> usize {
    let module = compile_to_lir(source);
    let cells: Vec<StaticRegion> = functions(&module)
        .flat_map(flat_instrs)
        .filter_map(|i| match i {
            InstrRef::MakeCaptureCell { region, .. } => Some(region),
            _ => None,
        })
        .collect();
    assert_eq!(cells.len(), 1, "one binder mints one cell: {source}");
    count_in_module(
        &module,
        |i| matches!(i, InstrRef::DecrefRegion { region_id } if *region_id == cells[0]),
    )
}

/// A `break` out of a pass jumps over the release of the pass's cell, so the
/// break's point takes a copy of it by region id.
///
/// The counter-factual: the cell's one release stands at the end of the pass,
/// which the pass that breaks never reaches, and each call strands a cell.
#[test]
fn a_break_out_of_a_pass_copies_the_cell_release() {
    let shapes = [
        "(fn [] (var n 0) \
           (while true \
             (let [@done false \
                   g (fn [] (assign done true))] \
               (assign n (%add n 1)) \
               (if (%lt 2 n) (g) nil) \
               (if done (break) nil))) \
           n)",
        "(fn [] (var n 0) \
           (while true \
             (var s n) \
             (assign n (%add n 1)) \
             (if (%lt 1 ((fn [] s))) (break) nil)) \
           n)",
    ];
    for source in shapes {
        assert_eq!(
            cell_releases(source),
            2,
            "the pass's end and the break each release the cell: {source}",
        );
    }
}

/// A `break` whose value reads the pass's cell leaves the cell's release where
/// it stands. The value borrows the cell's content, which the cell's free
/// cascade would release under the block's consumer.
#[test]
fn a_break_that_carries_a_read_of_the_cell_copies_no_release() {
    let source = "(fn [] (var n 0) \
                    (while true \
                      (let [@s n] \
                        ((fn [] (assign s (%add s 1)))) \
                        (assign n (%add n 1)) \
                        (if (%lt 2 n) (break s) nil))))";
    assert_eq!(
        cell_releases(source),
        1,
        "only the pass's end releases the cell"
    );
}
