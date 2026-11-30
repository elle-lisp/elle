// audited: 2026-11-29
//! A closure that tail-calls itself and passes itself as an argument releases its region once per call.
//!
//! docs/impl/region/rules.md

use super::*;

/// A tail call whose callee binding is also one of its arguments, `(self self …)`.
/// The frame holds one reference to the closure. Rule 5's move hands that reference
/// to the new activation's parameter, so the tail call must not also defer the
/// callee's release (`tail_callee_defers_release`). Two consumers of one reference
/// free the closure while the recursion still runs it (#1614).
///
/// Two binders, one per route the callee reaches the call: a parameter (`self`, the
/// callee of a top-level `def`) and a `let`-bound local closure that receives
/// itself. Each subject runs to its result first, since a debug build panics on the
/// freed region and a release build reads a recycled page. Then the mid-run gauge
/// reads the same shape over 200 calls, so a fix that refuses the deferral without
/// a release on the other path shows as a leak.
///
/// Counterfactual: the first subject panics on a stale region in a debug build.
#[test]
fn self_passing_tail_call_releases_the_callee_once() {
    use crate::pipeline::compile_file_repl;
    let param = "(def f (fn [self n] (if (= n 0) 0 (self self (- n 1)))))";
    let local = "(def g (fn [k] \
        (let [h (fn [self m] (if (= m 0) 0 (self self (- m 1))))] (h h k))))";

    for (prelude, call) in [(param, "(f f 3)"), (local, "(g 3)")] {
        let src = format!("{prelude} {call} {call} {call}");
        let mut rt = Runtime::new();
        let res = {
            let (_vm, symbols, cctx) = rt.parts();
            compile_file_repl(&src, symbols, cctx, "<embed>")
                .expect("compiles")
                .0
        };
        let (vm, _symbols, cctx) = rt.parts();
        let v = vm
            .execute_scheduled(&res, cctx)
            .expect("a self-passing tail call must not free the closure it runs");
        assert_eq!(
            v.as_int(),
            Some(0),
            "`{call}` counts down to 0 and returns it, got {v:?}"
        );
    }

    let live = mid_run_discriminator(Runtime::new(), "arena/region-count");
    assert!(
        live > 150,
        "gauge-live: the self-referential accumulator retains every prior, so region \
         growth over 200 iterations must be ~200 — got {live}; if small the gauge is \
         dead and every assertion below is vacuous",
    );
    for (prelude, call) in [(param, "(f f 3)"), (local, "(g 3)")] {
        let growth = mid_run_growth(Runtime::new(), prelude, call, "arena/region-count");
        assert!(
            growth < 50,
            "`{call}` must release its closure once per call: region growth over 200 \
             calls must be ~0, got {growth}",
        );
    }
}
