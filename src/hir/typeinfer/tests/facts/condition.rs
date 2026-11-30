// audited: 2026-11-29
//! What a condition proves: the arms of a branch that answer, the statements of a sequence, and a later part's write.
//!
//! src/hir/overview.md
//! docs/impl/typeinfer/facts.md
//!
//! Each accepted program reaches a `%`-op whose operand only the condition
//! proves, so a rule that proves nothing leaves the op refused. Each refused
//! program reaches one whose operand the condition does not prove, so a fact
//! that outlives its value lets the op read a payload of the wrong type.

use super::super::{compile_booted, compiled, count_emits};
use crate::hir::{BindingArena, Hir, HirKind};

/// Compile each source, and fail on the first one the compiler refuses.
fn all_compile(sources: &[&str]) {
    for src in sources {
        compiled(src);
    }
}

/// Compile each source, and fail on the first one the compiler accepts. The
/// refusal names the op the condition does not prove.
fn all_refused(sources: &[(&str, &str)]) {
    for (src, op) in sources {
        let err = compile_booted(src).map(|_| ()).expect_err(src);
        assert!(err.contains(op), "{src}: {err}");
    }
}

/// The arm that signals and the arm that answers `false` give no truthy
/// value, so the arm that tests `x` decides what the truthy side proves. Two
/// arms that both prove `x` an int prove it together, and the falsy side reads
/// the same way. The counter-factual: an `if` used as a condition proved
/// nothing, and each `%bit-and` was refused.
#[test]
fn an_arm_that_cannot_answer_adds_nothing_to_a_condition() {
    all_compile(&[
        "(defn low [x] (if (if (%int? x) true (error :x)) (%bit-and x 1) 0))",
        "(defn low [x] (if (if (%int? x) true false) (%bit-and x 1) 0))",
        "(defn low [x c] (if (if c (%int? x) (%int? x)) (%bit-and x 1) 0))",
        "(defn low [x] (if (if (%int? x) false (error :x)) 0 (%bit-and x 1)))",
    ]);
}

/// An arm that answers `true` with no fact about `x` leaves the truthy side
/// unproven. The guard against an intersection that kept one arm's facts.
#[test]
fn an_arm_that_answers_unproven_leaves_the_condition_unproven() {
    all_refused(&[
        (
            "(defn low [x c] (if (if c (%int? x) true) (%bit-and x 1) 0))",
            "%bit-and",
        ),
        (
            "(defn low [x c] (if (if (%int? x) false c) 0 (%bit-and x 1)))",
            "%bit-and",
        ),
    ]);
}

/// The grafted `<` over an int bound is a branch whose arm for operands that
/// are not two numbers signals unless `i` is a number. The counter-factual:
/// the branch proved nothing, and the `%add` was refused.
#[test]
fn the_grafted_lt_proves_its_operand_a_number() {
    all_compile(&["(defn step [i n]
                     (when (%not (%int? n)) (error :n))
                     (if (< i n) (%add i 1) i))"]);
}

/// Both arms of the branch statement fall through with `x` an int, the inner
/// sequence leaves what its guard leaves, and the sequence used as a condition
/// proves it. The counter-factual: only a branch with one diverging arm left a
/// fact, and each `%bit-and` was refused.
#[test]
fn a_branch_statement_and_a_sequence_leave_what_their_parts_leave() {
    all_compile(&[
        "(defn low [x c]
           (if c (when (%not (%int? x)) (error :a)) (when (%not (%int? x)) (error :b)))
           (%bit-and x 1))",
        "(defn low [x] (begin (when (%not (%int? x)) (error :x)) nil) (%bit-and x 1))",
        "(defn low [x] (if (begin (when (%not (%int? x)) (error :x)) true) (%bit-and x 1) 0))",
    ]);
}

/// One arm falls through with no guard, so the statement leaves nothing.
#[test]
fn a_branch_statement_with_one_unguarded_arm_leaves_nothing() {
    all_refused(&[(
        "(defn low [x c] (if c (when (%not (%int? x)) (error :a)) nil) (%bit-and x 1))",
        "%bit-and",
    )]);
}

/// A later operand writes `y`, or calls the closure that writes it, after the
/// first operand tested it. The counter-factual: the first operand's fact
/// stood in the then-branch, and `%bit-and` read the string's payload as an
/// int, answering 0. The last three rows guard the new readings: an `or`'s
/// falsy side, a sequence whose write follows its guard, and a `let` whose
/// body writes the binding its init tested.
#[test]
fn a_later_part_of_a_condition_ends_an_earlier_part_s_fact() {
    all_refused(&[
        (
            "(defn low [x] (var y x)
               (if (and (%int? y) (begin (assign y \"s\") true)) (%bit-and y 1) 0))
             (low 1)",
            "%bit-and",
        ),
        (
            "(defn low [x] (var y x)
               (def g (fn [] (assign y \"s\") true))
               (if (and (%int? y) (g)) (%bit-and y 1) 0))
             (low 1)",
            "%bit-and",
        ),
        (
            "(defn q [x] (var d x)
               (if (and (%ne d 0) (begin (assign d 0) true)) (%div 10 d) 0))
             (q 2)",
            "%div",
        ),
        (
            "(defn low [x] (var y x)
               (if (or (%not (%int? y)) (begin (assign y \"s\") false)) 0 (%bit-and y 1)))
             (low 1)",
            "%bit-and",
        ),
        (
            "(defn low [x] (var y x)
               (if (begin (when (%not (%int? y)) (error :y)) (assign y \"s\") true)
                 (%bit-and y 1)
                 0))
             (low 1)",
            "%bit-and",
        ),
        (
            "(defn low [x] (var y x)
               (if (let [t (%int? y)] (begin (assign y \"s\") t)) (%bit-and y 1) 0))
             (low 1)",
            "%bit-and",
        ),
    ]);
}

/// A later part that writes another binding leaves the fact standing.
#[test]
fn a_later_write_to_another_binding_keeps_the_fact() {
    all_compile(&["(defn low [x] (var y x) (var z 0)
                     (if (and (%int? y) (begin (assign z 1) true)) (%bit-and y 1) z))
                   (low 1)"]);
}

/// The number guards left in what each write to a binding named `name` stores.
fn guards_in_writes(h: &Hir, arena: &BindingArena, name: &str) -> usize {
    let mut n = match &h.kind {
        HirKind::Assign { target, value }
            if arena.get(*target).name == crate::value::SymbolId::of(name) =>
        {
            count_emits(value)
        }
        _ => 0,
    };
    h.for_each_child(|c| n += guards_in_writes(c, arena, name));
    n
}

/// The function is used as a value, so nothing proves `from`, and the counter
/// starts unknown. The grafted `<` proves `i` a number in the loop body, so the
/// fold deletes the `inc`'s guard. The counter-factual: the body read `i`
/// unknown, and the write kept the `+`'s raise.
#[test]
fn a_counter_started_from_a_parameter_keeps_no_number_guard_in_its_inc() {
    let (hir, arena) = compiled(
        "(defn from-param [gs from]
           (def n (length gs))
           (var i from)
           (while (and (< i n) (not (= (gs i) \"-\"))) (assign i (inc i)))
           i)
         (def fs [from-param])",
    );
    assert_eq!(guards_in_writes(&hir, &arena, "i"), 0);
}
