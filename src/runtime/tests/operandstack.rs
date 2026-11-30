// audited: 2026-11-30
//! What a loop leaves on the activation's operand stack.
//!
//! src/lir/emit/overview.md
//! docs/impl/vm.md
//!
//! The emitter simulates the operand stack per block and reaches a back edge at
//! whatever depth the block's instructions left. That depth must be the one
//! the loop header was fixed at. A body that arrives deeper makes the header
//! run one notch lower every pass, and the activation's stack grows for as
//! long as the loop does. A body that arrives shallower pops cells it never
//! pushed, and the stack falls into the frame's locals.
//!
//! No region gauge sees that growth: the cells live in the `Fiber`'s own
//! `SmallVec`, not in a region, so `arena/count` and `arena/region-count` stay
//! flat while RSS climbs. These pins read the depth directly instead.
//!
//! The emitter's own pin is `lir::emit::tests`; these run real Elle source
//! through the full stdlib, because which shapes need a `DupN` is decided by
//! the lowerer and the stdlib both.

use super::*;
use crate::pipeline::compile_file;

/// Run `src` as a file on the root fiber, and answer the operand depth it left
/// behind. A file's top-level bindings are locals of its one frame.
///
/// The root entry runs the body on a stack of its own and hands back the one
/// it found, so the depth is read from `VM::root_exit_depth`: the frame's
/// locals, plus any residue.
fn operand_depth_after(src: &str) -> usize {
    let mut rt = Runtime::new();
    let result = {
        let (_vm, symbols, cctx) = rt.parts();
        compile_file(src, symbols, cctx, "<embed>").expect("compiles")
    };
    let (vm, _symbols, _cctx) = rt.parts();
    vm.execute(&result).expect("runs");
    vm.root_exit_depth()
}

/// Run `src` as a file under the scheduler, as `elle` runs one, and answer the
/// integer it returns, or `None` when it fails or returns anything else. I/O
/// needs the scheduler.
fn answer_of(src: &str) -> Option<i64> {
    let mut rt = Runtime::new();
    let (vm, symbols, cctx) = rt.parts();
    let unit = compile_file(src, symbols, cctx, "<embed>").expect("compiles");
    vm.execute_scheduled(&unit, cctx)
        .ok()
        .and_then(|v| v.as_int())
}

/// A `while` over a mutable binding a closure also captures — the shape every
/// `(protect …)`, `(try …)` and `(fn [] …)` inside a counted loop writes.
///
/// The capture cells the binding needs put the loop's own `assign` through
/// `StoreCaptureCell`, whose two operands the emitter reaches with a `DupN`;
/// the copy's original then sits under a named cell, where a trim that stops at
/// a named cell cannot reach it.
fn captured_counter_loop(trips: i64) -> String {
    format!(
        "(var i 0) \
         (def keeper (fn [] i)) \
         (while (< i {trips}) (assign i (+ i 1))) \
         i"
    )
}

#[test]
fn a_captured_counter_loop_leaves_one_operand_depth_whatever_its_trip_count() {
    // Counter-factual: with the back edge trimming only trailing orphans, the
    // 400-trip run ends hundreds of cells above the 8-trip one and the two
    // depths differ by a multiple of the trip-count gap. Nothing else fails —
    // the loop still counts to `trips` and the locals still sit below the
    // residue — which is why this asserts the depth rather than the answer.
    let shallow = operand_depth_after(&captured_counter_loop(8));
    let deep = operand_depth_after(&captured_counter_loop(400));
    assert_eq!(
        deep, shallow,
        "a loop whose body pushes nothing per iteration must leave the operand \
         stack at one depth whatever its trip count",
    );
}

/// A `while` whose `when` assigns a binding a closure captures, on the third
/// trip alone, and nothing reads the `assign`'s value. A `print` of nothing
/// follows the loop: the graft places its body in the file's frame, where its
/// port and its string are an operand and a local beside each other.
///
/// The store leaves an orphan under the value `UpdateCapture` pushes back, and
/// a trip that skips the store leaves neither, so the `when` merges two arms of
/// different depths.
fn skipped_captured_assign_loop(trips: i64) -> String {
    format!(
        "(var tp nil) \
         (var i 0) \
         (def keeper (fn [] tp)) \
         (while (< i {trips}) (when (= i 2) (assign tp i)) (assign i (+ i 1))) \
         (print \"\") \
         i"
    )
}

#[test]
fn a_skipped_store_to_a_captured_binding_leaves_the_frame_its_locals() {
    // Counter-factual: with the forward trim stopping at the pushed-back value,
    // the store's arm fixes the merge two cells deep. Each trip that skips the
    // store reaches the back edge two cells shallower than the simulation says,
    // and the back edge pops two cells it never pushed, out of the frame's
    // locals. The `print` then pushes its port where a local lives, a store to
    // that local overwrites it, and `port/write` fails on a string.
    for trips in [3, 8] {
        assert_eq!(
            answer_of(&skipped_captured_assign_loop(trips)),
            Some(trips),
            "{trips} trips: a `when` whose store to a captured binding is \
             skipped must leave the frame's locals in place",
        );
    }
}

#[test]
fn a_protect_in_a_captured_counter_loop_leaves_one_operand_depth() {
    // `protect` runs its body in a child fiber, so the loop body's closure
    // captures the counter and the whole park/resume path runs per trip. The
    // residue is the caller activation's, and a park carries it: the frame's
    // saved stack is the one that grows.
    let src = |trips: i64| {
        format!(
            "(var i 0) \
             (while (< i {trips}) (protect (error i)) (assign i (+ i 1))) \
             i"
        )
    };
    let shallow = operand_depth_after(&src(8));
    let deep = operand_depth_after(&src(400));
    assert_eq!(
        deep, shallow,
        "a `protect` whose body captures the loop counter must leave the \
         operand stack at one depth whatever its trip count",
    );
}
