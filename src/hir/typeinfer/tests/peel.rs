// audited: 2026-12-01
//! Which loops run their first turn ahead of the loop, and what a peeled loop computes.
//!
//! docs/impl/typeinfer/peel.md

use super::{compiled, count_emits, run_booted};
use crate::hir::{BindingArena, Hir, HirKind};
use crate::value::{SymbolId, Value};

/// Every loop in the tree, outermost first.
fn loops(h: &Hir) -> Vec<&Hir> {
    let mut found = Vec::new();
    if matches!(h.kind, HirKind::Loop { .. }) {
        found.push(h);
    }
    h.for_each_child(|c| found.extend(loops(c)));
    found
}

/// How many writes the tree holds to a binding spelled `name`. A loop that
/// stays whole writes its counter once; a peeled one writes it in the first
/// turn, in the loop, and where the loop hands it back.
fn writes_to(h: &Hir, arena: &BindingArena, name: &str) -> usize {
    let mut n = usize::from(matches!(
        &h.kind,
        HirKind::Assign { target, .. } if arena.get(*target).name == SymbolId::of(name)
    ));
    h.for_each_child(|c| n += writes_to(c, arena, name));
    n
}

/// The array holds the function as a value, so no call site proves `from`.
const FROM_PARAM: &str = "(defn from-param [gs from]
                            (def n (length gs))
                            (var i from)
                            (while (and (< i n) (not (= (gs i) \"-\"))) (assign i (inc i)))
                            i)
                          (def fs [from-param])";

/// Every turn after the first starts from the number the turn before it
/// wrote, so the loop holds no raise of the grafted `<`. The first turn keeps
/// them. The counter-factual: the head joined the unknown start, and every
/// turn ran the `<`'s type dispatch and its raises.
#[test]
fn a_counter_from_a_parameter_keeps_no_guard_in_its_loop() {
    let (hir, _) = compiled(FROM_PARAM);
    let found = loops(&hir);
    assert_eq!(found.len(), 1, "the function holds one loop");
    assert_eq!(
        count_emits(found[0]),
        0,
        "no raise of < is left in the loop"
    );
    assert!(count_emits(&hir) > 0, "the first turn keeps the raises");
}

/// The counter from the peel document: each way a turn ends, on the first turn
/// and on a later one, leaves the counter where code after the loop reads it.
const COUNT_TO: &str = "(defn count-to [from limit stop]
                          (var i from)
                          (while (< i limit)
                            (when (= i stop) (break))
                            (assign i (inc i)))
                          i)
                        (def counters [count-to])
                        (def count-with (counters 0))";

/// The peeled loop computes what the whole loop computed. The counter-factual
/// is a first turn that exits with the counter unwritten: code after the loop
/// read the loop's own binding, which only a later turn binds.
#[test]
fn a_peeled_loop_computes_what_the_loop_computed() {
    let (hir, arena) = compiled(COUNT_TO);
    assert!(
        writes_to(&hir, &arena, "i") > 1,
        "the first turn is a copy of the body"
    );
    for (call, expected) in [
        ("(count-with 7 3 -1)", Value::int(7)),
        ("(count-with 0 10 0)", Value::int(0)),
        ("(count-with 0 10 4)", Value::int(4)),
        ("(count-with 0 10 -1)", Value::int(10)),
        ("(count-with 0.5 3 -1)", Value::float(3.5)),
    ] {
        let src = format!("{COUNT_TO} {call}");
        assert_eq!(run_booted(&src), expected, "{call}");
    }
}

/// `i` hands back an int where it entered unknown, but no test in the body
/// reads it, so the fold gains nothing and the body is not copied. The
/// counter-factual is a peel of every loop whose head a turn narrows.
#[test]
fn a_body_with_no_test_over_the_counter_stays_whole() {
    let (hir, arena) = compiled(
        "(defn g [from k]
           (var i from)
           (var j 0)
           (while (< j k) (assign i 1) (assign j (inc j)))
           i)
         (def gs [g])",
    );
    assert_eq!(writes_to(&hir, &arena, "i"), 1);
}

/// A lambda in the body declines the peel, although the body gains from it.
/// The counter-factual: the copy held a second node for the lambda, which no
/// closure template or declared ceiling is keyed by.
#[test]
fn a_body_that_holds_a_lambda_stays_whole() {
    let (hir, arena) = compiled(
        "(defn h [gs from cb]
           (def n (length gs))
           (var i from)
           (while (< i n) (cb (fn [] n)) (assign i (inc i)))
           i)
         (def hs [h])",
    );
    assert_eq!(writes_to(&hir, &arena, "i"), 1);
}

/// `s` hands back a string, and the body's `string?` test decides under it,
/// but the write back at the loop's exit would move a heap value between two
/// bindings. The counter-factual is a peel that read the gain alone.
#[test]
fn a_loop_that_hands_back_a_string_stays_whole() {
    let (hir, arena) = compiled(
        "(defn w [from]
           (var s from)
           (while (and (string? s) (< (length s) 3)) (assign s (string s \"x\")))
           s)
         (def ws [w])",
    );
    assert_eq!(writes_to(&hir, &arena, "s"), 1);
}
