// audited: 2026-11-30
//! A closure that tail-calls itself through a cell leaves nothing at teardown, however deep it recursed.
//!
//! docs/impl/region/owner.md
//! docs/impl/region/reads.md

use super::*;
use crate::config::JitPolicy;
use crate::pipeline::eval_all;
use crate::value::Value;

/// The regions a runtime with no stdlib leaves after running `src` under `jit`
/// and tearing down, with the program's answer.
fn residue_after(src: &str, jit: JitPolicy) -> (Value, usize) {
    let mut rt = Runtime::without_stdlib();
    rt.vm().runtime_config.jit = jit;
    let answer = {
        let (vm, symbols, cctx) = rt.parts();
        eval_all(src, symbols, vm, cctx, "<cellcallee>").expect("runs")
    };
    (answer, rt.teardown().live_regions)
}

/// A `def @` closure reads itself through its cell, and each read takes a
/// counted reference. Every trip of the recursion is a tail call that strands
/// that reference, and the new activation takes it over.
///
/// The counter-factual is an activation that keeps one release for a region it
/// already owes: n trips strand n references and release one. The closure's
/// region then outlives teardown at any depth past 1. A depth of 1 makes one
/// tail call and reads clean either way, which is why the subject recurses 5
/// deep. The plain `def` beside it calls `self`, takes no reference, and must
/// read the same.
#[test]
fn a_self_tail_call_through_a_cell_releases_every_trip() {
    let subject = "(def @foo (fn [n] (if (%eq n 0) 0 (foo (%sub n 1))))) (foo 5)";
    let control = "(def foo (fn [n] (if (%eq n 0) 0 (foo (%sub n 1))))) (foo 5)";
    for jit in [JitPolicy::Off, JitPolicy::Eager] {
        let (answer, left) = residue_after(control, jit.clone());
        assert_eq!(answer.as_int(), Some(0), "the control counts down to 0");
        assert_eq!(
            left, 0,
            "under {jit:?}, a plain `def` recursing 5 deep leaves {left} regions"
        );
        let (answer, left) = residue_after(subject, jit.clone());
        assert_eq!(answer.as_int(), Some(0), "the subject counts down to 0");
        assert_eq!(
            left, 0,
            "under {jit:?}, a `def @` closure that tail-calls itself 5 deep through its \
             cell leaves {left} regions at teardown"
        );
    }
}
