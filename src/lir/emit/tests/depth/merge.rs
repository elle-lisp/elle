// audited: 2026-11-30
//! What an arm's jump into a merge owes the operand stack: every trailing cell the merge never reads, named or not.
//!
//! src/lir/emit/overview.md

use super::*;

/// A diamond whose `then` arm ends the way an unread `assign` to a captured
/// binding does: an orphan under a cell the map names, and no block reads
/// either. The `else` arm leaves nothing. The sentinel 42 stays on the operand
/// stack under the diamond, and the merge returns it.
///
/// The `then` arm is emitted first, so its jump fixes the merge's depth.
fn unread_store_arm_func(cond: bool) -> LirOwned {
    let [new, old, park] = orphan_under(Reg(2), Reg(3), 0);
    LirFixture::new(Arity::Exact(0))
        .num_locals(3)
        .block(
            0,
            &[
                konst(Reg(0), 42),
                InstrRef::Const {
                    dst: Reg(1),
                    value: ConstRef::Bool(cond),
                },
            ],
            Terminator::Branch {
                cond: Reg(1),
                then_label: Label(1),
                else_label: Label(2),
            },
        )
        .block(1, &[new, old, park], Terminator::Jump(Label(3)))
        .block(2, &[], Terminator::Jump(Label(3)))
        .block(3, &[], Terminator::Return(Reg(0)))
        .build()
}

#[test]
fn a_forward_edge_pops_a_named_cell_its_target_never_reads() {
    // Counter-factual: with the trim stopping at the named cell, the `then`
    // arm fixes the merge two cells deeper than the `else` arm leaves it. The
    // merge's `DupN` counts from the top, so on the `else` path it reads a
    // reserved local, and the run answers nil in place of the sentinel.
    for cond in [true, false] {
        assert_eq!(
            run_int(&unread_store_arm_func(cond)),
            Some(42),
            "cond {cond}: an arm that leaves a cell no block reads must still \
             reach the merge at the depth the other arm leaves",
        );
    }
}

/// A branch whose `then` arm tail calls a native, stores the result into slot
/// 0, and jumps to the merge. A native that completes leaves its one result on
/// the stack, where a closure callee would have replaced the frame.
///
/// Slot 2 holds the sentinel the function returns, the first casualty of a pop
/// below the frame's reserved region.
fn tail_call_arm_func() -> LirOwned {
    let tail_call = InstrRef::tail_call(
        Reg(5),
        Reg(4),
        &[Reg(2), Reg(3)],
        false,
        crate::hir::region::StaticRegion::new(1).expect("nonzero"),
    );
    let noop = InstrRef::ValueConst {
        dst: Reg(4),
        value: crate::value::Value::native_fn(&crate::primitives::def::NOOP_PRIM),
    };
    LirFixture::new(Arity::Exact(0))
        .num_locals(3)
        .block(
            0,
            &[
                konst(Reg(0), 42),
                store(2, Reg(0)),
                InstrRef::Const {
                    dst: Reg(1),
                    value: ConstRef::Bool(true),
                },
            ],
            Terminator::Branch {
                cond: Reg(1),
                then_label: Label(1),
                else_label: Label(2),
            },
        )
        .block(
            1,
            &[
                konst(Reg(2), 1),
                konst(Reg(3), 2),
                noop,
                tail_call,
                store(0, Reg(5)),
            ],
            Terminator::Jump(Label(3)),
        )
        .block(
            2,
            &[konst(Reg(6), 0), store(0, Reg(6))],
            Terminator::Jump(Label(3)),
        )
        .block(3, &[load(Reg(7), 2)], Terminator::Return(Reg(7)))
        .build()
}

#[test]
fn a_forward_edge_after_a_native_tail_call_pops_only_cells_the_stack_holds() {
    // Counter-factual: with the simulation keeping the callee and the arguments
    // after the `TailCall`, the store pops the callee's cell, and the two
    // argument cells stay named. No block reads them, so the arm's jump pops
    // both off a stack that holds neither. The pops fall through the reserved
    // region, the sentinel's slot goes, and the run does not return 42.
    assert_eq!(
        run_int(&tail_call_arm_func()),
        Some(42),
        "a jump after a native tail call must pop only cells the real stack holds",
    );
}
