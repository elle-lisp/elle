// audited: 2026-12-27
//! A raise falls through: a restart runs the statement after it, or supplies the value it stands for.
//!
//! src/hir/overview.md
//! docs/impl/typeinfer/facts.md
//!
//! Each refused program reaches a `%`-op over an operand only a raising guard
//! tested. The counter-factual for them all: the raise read as an exit, so
//! each compiled, and a restart ran the op over the value the guard rejected.

use super::super::{compile_booted, compiled, run_booted};
use crate::value::Value;

/// Compile each source, and fail on the first one the compiler accepts. The
/// refusal names the op.
fn all_refused(sources: &[(&str, &str)]) {
    for (src, op) in sources {
        let err = compile_booted(src).map(|_| ()).expect_err(src);
        assert!(err.contains(op), "{src}: {err}");
    }
}

#[test]
fn a_guard_statement_that_raises_proves_nothing_after_it() {
    all_refused(&[
        (
            "(defn low [x] (when (%not (%int? x)) (error :x)) (%bit-and x 1))",
            "%bit-and",
        ),
        (
            "(defn low [x] (when (%not (%int? x)) (let [e (error :x)] e)) (%bit-and x 1))",
            "%bit-and",
        ),
        (
            "(defn low [x c]
               (if c (when (%not (%int? x)) (error :a)) (when (%not (%int? x)) (error :b)))
               (%bit-and x 1))",
            "%bit-and",
        ),
    ]);
}

#[test]
fn a_zero_guard_that_raises_proves_no_divisor() {
    all_refused(&[(
        "(defn q [d] (if (%int? d) (begin (when (%eq d 0) (error :zero)) (%div 10 d)) 0))",
        "%div",
    )]);
}

/// The restart supplies the condition's value, so `true` takes the branch.
#[test]
fn an_arm_of_a_condition_that_raises_proves_nothing() {
    all_refused(&[
        (
            "(defn low [x] (if (if (%int? x) true (error :x)) (%bit-and x 1) 0))",
            "%bit-and",
        ),
        (
            "(defn low [x] (if (begin (when (%not (%int? x)) (error :x)) true) (%bit-and x 1) 0))",
            "%bit-and",
        ),
    ]);
}

/// The grafted `<` raises over operands it cannot order, and a restart can
/// answer that raise with `true`.
#[test]
fn the_grafted_lt_proves_nothing_about_its_operand() {
    all_refused(&[(
        "(defn step [i n] (if (%int? n) (if (< i n) (%add i 1) i) 0))",
        "%add",
    )]);
}

/// The site after a raise is read as any other site is.
#[test]
fn a_site_after_a_certain_raise_is_checked() {
    all_refused(&[("(defn f [] (error :x) (%add \"a\" 1))", "%add")]);
}

/// The over-rejection guard: an op in the branch its test governs proves, with
/// the raise in the other arm.
#[test]
fn an_op_in_the_tested_branch_proves() {
    for src in [
        "(defn low [x] (if (%int? x) (%bit-and x 1) (error :x)))",
        "(defn q [d] (if (%int? d) (if (%eq d 0) (error :zero) (%div 10 d)) (error :int)))",
    ] {
        compiled(src);
    }
}

/// The restart answers the whole branch, and no op reads the string.
#[test]
fn a_restart_supplies_the_result_of_the_branch() {
    let src = "(defn low [x] (if (%int? x) (%bit-and x 1) (error :x)))
               (def f (fiber/new (fn [] (low \"s\")) |:error|))
               (fiber/resume f)
               (fiber/resume f 41)";
    assert_eq!(run_booted(src), Value::int(41), "{src}");
}

/// A wrapper that stays a call raises over an operand that is no number, so
/// its result proves a number only where every operand does.
#[test]
fn a_wrapper_that_stays_a_call_proves_what_its_operands_do() {
    all_refused(&[("(defn f [a b c] (%mul (+ a b c) 1)) (def g f)", "%mul")]);
    compiled("(defn f [a b c] (%mul (+ a b c) 1)) (f 1 2 3)");
}
