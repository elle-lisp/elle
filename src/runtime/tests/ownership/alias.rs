// audited: 2026-11-30
//! Two captures of one closure that name one region run clean in a debug build, on every path a branch takes.
//!
//! docs/impl/region/capturealias.md

use super::*;

/// The integer `src` answers, run once on a runtime of its own.
fn answer(src: &str) -> i64 {
    use crate::pipeline::compile_file_repl;
    let mut rt = Runtime::without_stdlib();
    let result = {
        let (_vm, symbols, cctx) = rt.parts();
        compile_file_repl(src, symbols, cctx, "<embed>")
            .expect("compiles")
            .0
    };
    let (vm, _symbols, cctx) = rt.parts();
    vm.execute_scheduled(&result, cctx)
        .expect("runs")
        .as_int()
        .expect("the program answers an integer")
}

/// `b` is bound to `a`. A push through one capture shows through the other, and
/// fifty runs leave no region behind.
///
/// The trap: a release build answers 1 either way. Only a debug build checks that a
/// region takes one owner, so this pin fails in the dev profile alone.
#[test]
fn two_captures_of_one_value_run_clean() {
    assert_eq!(
        answer("(let [a (@array) b a] ((fn [] (begin (%array-push a 1) (length b)))))"),
        1,
    );
    let growth = steady_region_growth(
        "(begin (let [a (@array) b a] \
                  ((fn [] (begin (%array-push a 1) (length b))))) \
                nil)",
    );
    assert!(
        growth <= 0,
        "the closure's array frees with it; per-run region growth {growth}",
    );
}

/// `b` is bound to `a` or to a fresh array, and each path runs clean. On the first
/// path the two captures hold one array; on the second they hold two.
#[test]
fn captures_naming_unequal_regions_run_clean() {
    let shape = |test: &str| {
        format!(
            "(let [a (@array) b (if {test} a (@array))] \
               ((fn [] (begin (%array-push a 1) (length b)))))"
        )
    };
    assert_eq!(answer(&shape("(%lt (length a) 1)")), 1, "b holds a");
    assert_eq!(
        answer(&shape("(%lt (length a) 0)")),
        0,
        "b holds a fresh array"
    );
}
