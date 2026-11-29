// audited: 2026-11-29
//! A loop's lowering claims no region slot for its scope: a slot the scope's region holds is one an instruction names.
//!
//! docs/impl/lir.md

use super::*;

/// The static region slots the instructions and terminators of every function
/// in `module` name, read off their debug form, which prints every slot as
/// `StaticRegion(N)`.
fn named_slots(module: &FrozenModule) -> Vec<u32> {
    let mut text = String::new();
    for func in functions(module) {
        for block in func.view().blocks() {
            for instr in block.instrs() {
                text.push_str(&format!("{instr:?}\n"));
            }
            text.push_str(&format!("{:?}\n", block.terminator()));
        }
    }
    let mut slots = Vec::new();
    for piece in text.split("StaticRegion(").skip(1) {
        let digits: String = piece.chars().take_while(char::is_ascii_digit).collect();
        slots.push(digits.parse().expect("a StaticRegion prints its slot"));
    }
    slots
}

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
