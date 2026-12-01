// audited: 2026-12-01
//! What a grafted call's record gives the definition it stood for, in every round of the fold.
//!
//! docs/impl/graft.md

use super::{compiled, count_emits};

/// A grafted call in an arm the fold deletes keeps the type it recorded. `each`
/// expands to one arm for each kind of sequence, and over an array the fold
/// deletes every arm but the array's. Every arm passed `g` a float, so the same
/// fold deletes the number guard of the `*` in `h`.
///
/// The counter-factual: the next round read each deleted arm's record as
/// unknown, because the `let` it names went with the arm, and the contract
/// rejected the `%mul` whose guard was already gone.
#[test]
fn a_call_in_an_arm_the_fold_deletes_keeps_its_record() {
    for src in [
        "(defn h [g] (* 0.7 g)) (each s in [1 2] (h (+ 0.5 0.5)))",
        "(defn h [g] (* 0.7 g)) (each s in @[1 2] (h (float 1)))",
        "(defn h [g] (* 0.7 g)) (def xs [1 2]) (each s in xs (h (+ 0.5 0.5)))",
        "(defn h [g] (* 0.7 g)) (defn k [] (each s in [1 2] (h (+ 0.5 0.5)))) (k)",
    ] {
        let (hir, _) = compiled(src);
        assert_eq!(count_emits(&hir), 0, "{src}: no guard of * is left");
    }
}

/// A peel copies a loop's body, grafted bodies included, and the copy passes
/// the definition what the body it copies passes. Each occurrence the record
/// names then names its copy too, and a `let` the copy rebinds contributes
/// again, from the prior of the one it copies. The counter-factual: the record
/// named the loop's occurrences alone, and the definition joined the later
/// turns' narrower type without the first turn's.
#[test]
fn the_copy_of_a_grafted_body_still_counts() {
    use crate::hir::binding::Binding;
    use crate::hir::expr::HirId;
    use crate::hir::typeinfer::graft::{Contribution, GraftRecord, Operand, Readings};
    use crate::hir::types::TypeInterner;

    let (f, x, y) = (Binding(0), Binding(1), Binding(2));
    let (local, copied_local) = (Binding(3), Binding(4));
    let (seen, copied) = (HirId(10), HirId(11));
    let mut record = GraftRecord::default();
    record.push(Contribution::new(f, x, Operand::Occurrences(vec![seen], y)));
    record.push(Contribution::new(f, y, Operand::Local(local)));
    let mut readings = Readings::unread(&record);
    readings.set(1, TypeInterner::INT);

    let ids = [(seen, copied)].into_iter().collect();
    let bindings = [(local, copied_local)].into_iter().collect();
    let copies = record.follow_copy(&ids, &bindings);
    readings.follow(&copies);

    assert_eq!(
        record.tracked_nodes().collect::<Vec<_>>(),
        vec![seen, copied]
    );
    let c = &record.contributions()[2];
    assert!(matches!(c.operand, Operand::Local(b) if b == copied_local));
    assert_eq!((c.function, c.param), (f, y));
    assert_eq!(readings.get(2), TypeInterner::INT);
}
