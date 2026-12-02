// audited: 2026-12-01
//! The live-out sets the dataflow pass records: which bindings a node leaves live.
//!
//! docs/impl/region/anchors.md

use super::*;

#[test]
fn test_dead_binding() {
    let (arena, symbols, info) = analyze("(let [x 1] 42)");
    if let Some(x) = find_binding(&info, &arena, &symbols, "x") {
        assert!(
            !is_live_anywhere(&info, x),
            "dead binding x should not be live"
        );
    }
}

#[test]
fn test_live_binding() {
    let (arena, symbols, info) = analyze("(let [x 1] x)");
    let x = find_binding(&info, &arena, &symbols, "x").expect("x not found");
    assert!(
        is_live_anywhere(&info, x),
        "x should be live between def and use"
    );
}

#[test]
fn test_if_branch_liveness() {
    let (arena, symbols, info) = analyze("(let [x 1] (if (cond_var) x 2))");
    let x = find_binding(&info, &arena, &symbols, "x").expect("x not found");
    assert!(is_live_anywhere(&info, x), "x should be live before if");
}

#[test]
fn test_loop_liveness() {
    let (arena, symbols, info) = analyze("(begin (def @i 0) (while (< i 10) (assign i (+ i 1))))");
    let i_bindings: Vec<Binding> = info
        .def_site
        .keys()
        .filter(|&&b| symbols.name(arena.get(b).name) == Some("i"))
        .copied()
        .collect();
    assert!(!i_bindings.is_empty());
    assert!(
        i_bindings.iter().any(|&b| is_live_anywhere(&info, b)),
        "loop param i should be live across iterations"
    );
}

#[test]
fn test_lambda_capture_liveness() {
    let (arena, symbols, info) = analyze("(let [x 1] (let [ff (fn () x)] (ff)))");
    let x = find_binding(&info, &arena, &symbols, "x").expect("x not found");
    assert!(
        is_live_anywhere(&info, x),
        "captured x should be live at lambda"
    );
}

/// Every operand of each `and` and `or` in `source` has a live-out that holds
/// the form's own. Answers how many operands it checked.
fn assert_operands_keep_the_forms_live_out(source: &str) -> usize {
    fn walk(h: &super::Hir, info: &DataflowInfo, checked: &mut usize) {
        if let HirKind::And(exprs) | HirKind::Or(exprs) = &h.kind {
            let after = &info.live_out[&h.id];
            assert!(!after.is_empty(), "a binding is read after the form");
            for e in exprs {
                let mut joined = info.live_out[&e.id].clone();
                joined.union_with(after);
                assert_eq!(
                    joined, info.live_out[&e.id],
                    "operand @{} drops a binding live after the form @{}",
                    e.id.0, h.id.0,
                );
                *checked += 1;
            }
        }
        h.for_each_child(|c| walk(c, info, checked));
    }
    let (hir, _arena, _symbols, info) = analyze_with_hir(source);
    let mut checked = 0;
    walk(&hir, &info, &mut checked);
    checked
}

/// A short circuit leaves the form right after any operand. The
/// counter-factual: an operand's live-out was the next operand's live-in alone,
/// so `y`, which the second operand writes and the code after the form reads,
/// was dead after `x` (#1278).
#[test]
fn an_and_operand_keeps_the_forms_live_out() {
    let checked = assert_operands_keep_the_forms_live_out(
        "(fn (x) (def @y 0) (and x (begin (assign y 1) true)) y)",
    );
    assert_eq!(checked, 2, "the and's two operands");
}

#[test]
fn an_or_operand_keeps_the_forms_live_out() {
    let checked = assert_operands_keep_the_forms_live_out(
        "(fn (x) (def @y 0) (or x (begin (assign y 1) false)) y)",
    );
    assert_eq!(checked, 2, "the or's two operands");
}
