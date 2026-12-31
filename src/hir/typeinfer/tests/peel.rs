// audited: 2026-12-30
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
                            (while (and (number? i) (< i n) (not (= (gs i) \"-\")))
                              (assign i (inc i)))
                            i)
                          (def fs [from-param])";

/// Every turn after the first starts from the number the turn before it
/// wrote, so the loop peels, and it holds no raise of the grafted `<`. The
/// counter-factual: the head joined the unknown start, and every turn tested
/// the counter again.
#[test]
fn a_counter_from_a_parameter_keeps_no_guard_in_its_loop() {
    let (hir, arena) = compiled(FROM_PARAM);
    let found = loops(&hir);
    assert_eq!(found.len(), 1, "the function holds one loop");
    assert_eq!(
        count_emits(found[0]),
        0,
        "no raise of < is left in the loop"
    );
    assert!(writes_to(&hir, &arena, "i") > 1, "the first turn is a copy");
}

/// A restart can answer the grafted `<`, so a true comparison proves nothing
/// about the counter, and no turn hands back a number. The counter-factual: the
/// `<`'s raise read as an exit, and the loop peeled on a proof a restart breaks.
#[test]
fn a_counter_its_loop_does_not_test_stays_whole() {
    let (hir, arena) = compiled(
        "(defn f [n from] (var i from) (while (< i n) (assign i (inc i))) i)
         (def fs [f])",
    );
    assert_eq!(writes_to(&hir, &arena, "i"), 1);
}

/// The counter from the peel document: each way a turn ends, on the first turn
/// and on a later one, leaves the counter where code after the loop reads it.
const COUNT_TO: &str = "(defn count-to [from stop]
                          (var i from)
                          (while (and (number? i) (< i 10))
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
        ("(count-with 12 -1)", Value::int(12)),
        ("(count-with 0 0)", Value::int(0)),
        ("(count-with 0 4)", Value::int(4)),
        ("(count-with 0 -1)", Value::int(10)),
        ("(count-with 7.5 -1)", Value::float(10.5)),
    ] {
        let src = format!("{COUNT_TO} {call}");
        assert_eq!(run_booted(&src), expected, "{call}");
    }
}

/// `i` enters as the int 0, and every turn hands it back an int, so no read
/// in the body narrows and the fold gains nothing. The counter-factual is a
/// peel of every loop the peel can take.
#[test]
fn a_counter_that_enters_with_the_type_its_turns_hand_back_stays_whole() {
    let (hir, arena) = compiled(
        "(defn from-zero [gs from]
           (def n (length gs))
           (var i 0)
           (while (and (< i n) (not (= (gs i) \"-\"))) (assign i (inc i)))
           i)
         (def fs [from-zero])",
    );
    assert_eq!(writes_to(&hir, &arena, "i"), 1);
}

/// A lambda in the body declines the peel, although the body gains from it.
/// Its body is a tail call, so it holds no `return` that would decline the
/// peel on its own. The counter-factual: the copy held a second node for the
/// lambda, which no closure template or declared ceiling is keyed by.
#[test]
fn a_body_that_holds_a_lambda_stays_whole() {
    let (hir, arena) = compiled(
        "(defn h [gs from cb]
           (def n (length gs))
           (var i from)
           (while (< i n) (cb (fn [] (cb n))) (assign i (inc i)))
           i)
         (def hs [h])",
    );
    assert_eq!(writes_to(&hir, &arena, "i"), 1);
}

/// `s` hands back a pair, and the body's `pair?` test decides under it, but
/// the write back at the loop's exit would move a heap value between two
/// bindings. The counter-factual is a peel that read the gain alone.
#[test]
fn a_loop_that_hands_back_a_list_stays_whole() {
    let (hir, arena) = compiled(
        "(defn w [from]
           (var s from)
           (while (and (pair? s) (< (length s) 3)) (assign s (pair 1 s)))
           s)
         (def ws [w])",
    );
    assert_eq!(writes_to(&hir, &arena, "s"), 1);
}
