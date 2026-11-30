// audited: 2026-11-29
//! The point each arm of a binding's branch init opens, where a tail call reads the binding whole.
//!
//! docs/impl/region/bound.md

use super::*;

/// The slot the first parameter of `func` is copied into at entry.
fn first_param_slot(func: &LirOwned) -> u16 {
    let entry: Vec<InstrRef<'_>> = func.view().block(0).instrs().collect();
    entry
        .windows(2)
        .find_map(|w| match (w[0], w[1]) {
            (InstrRef::LoadCaptureRaw { dst, .. }, InstrRef::StoreLocal { slot, src })
                if src == dst =>
            {
                Some(slot)
            }
            _ => None,
        })
        .expect("the entry copies its first parameter into a local")
}

/// Whether `func` releases slot `slot` by value, with its stamp, in a block
/// ahead of any tail call.
fn releases_early(func: &LirOwned, slot: u16) -> bool {
    early_releases(func, slot)
        .into_iter()
        .any(|(_, _, stamped)| stamped)
}

/// `gs` is bound to a branch whose first arm makes a fresh list and whose
/// other arm is `s` itself, and the tail call reads `gs` whole. On the list
/// path the callee receives the list, and the frame still owes its release of
/// `s`. So that arm releases `s` once the list is built, and stamps the slot so
/// the copy behind the call does nothing.
///
/// The counter-factual: the call read `gs` as naming `s` on every path, and
/// left the release of `s` behind the `TailCall`, where the closure path never
/// runs it. Each call through the list arm stranded `s`. The second shape is
/// the same branch bound by a `let`, beside a later operand that reads `gs`.
/// On the list path that read reaches the list, not `s`.
#[test]
fn a_bound_branch_arm_releases_what_only_its_sibling_hands_the_call() {
    let module = compile_to_lir(
        "(begin (def walk (fn (gs) (block :w (length gs)))) \
                (def held (fn (s) (def gs (if (%int? s) (list s) s)) (walk gs))) \
                (held 1) (held (list 2)))",
    );
    let held = named(&module, "held");
    let s = first_param_slot(held);
    assert!(
        releases_early(held, s),
        "the list arm does not release s (slot {s}) ahead of the tail call",
    );

    let module = compile_to_lir(
        "(begin (def walk (fn (gs n) (block :w (length gs)))) \
                (def held (fn (s) (let [gs (if (%int? s) (list s) s)] \
                                    (walk gs (length gs))))) \
                (held 1) (held (list 2)))",
    );
    let held = named(&module, "held");
    let s = first_param_slot(held);
    assert!(
        releases_early(held, s),
        "the list arm of the let does not release s (slot {s}) ahead of the tail call",
    );
}

/// A form after the binder reads `s` by its own name: a `def`, a later operand,
/// or a closure that captures it. Each runs after the arm on every path, so a
/// release in the arm frees what it reads, and the arm runs none.
///
/// The counter-factual: the point read only the call's operands as later, as an
/// operand arm's point does. It released `s` at the arm's end, and the read
/// that follows touched a reclaimed page.
#[test]
fn a_bound_branch_arm_releases_nothing_a_later_form_reads() {
    for body in [
        "(def gs (if (%int? s) (list s) s)) (def n (length s)) (walk gs n)",
        "(def gs (if (%int? s) (list s) s)) (walk gs (length s))",
        "(def gs (if (%int? s) (list s) s)) (walk gs (fn () s))",
    ] {
        let module = compile_to_lir(&format!(
            "(begin (def walk (fn (gs n) (block :w (length gs)))) \
                    (def held (fn (s) {body})) \
                    (held 1) (held (list 2)))"
        ));
        let held = named(&module, "held");
        let s = first_param_slot(held);
        assert!(
            !releases_early(held, s),
            "the list arm releases s (slot {s}) ahead of a later read of it in {body}",
        );
    }
}
