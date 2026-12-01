// audited: 2026-12-01
//! The names an undefined variable's error suggests: the same three, in one order, on every compile.
//!
//! docs/bindings.md

use super::*;

/// The suggestions of the one undefined-variable error `source` analyzes to.
fn suggestions(source: &str) -> Vec<String> {
    let result = analyze_file(source);
    match &result.errors[..] {
        [e] => match &e.kind {
            crate::error::ErrorKind::UndefinedVariable { suggestions, .. } => suggestions.clone(),
            other => panic!("{source}: expected an undefined variable, got {other:?}"),
        },
        errors => panic!("{source}: expected one error, got {errors:?}"),
    }
}

/// Each compile builds its scopes' maps afresh, and each std `HashMap` draws
/// hash keys of its own, so several compiles in one process meet several key
/// orders. The counter-factual sorted by distance alone, so the ties at
/// distance 1 came out in the map's order: `f, +, e` on one run and `f, -, =`
/// on the next.
#[test]
fn an_undefined_names_suggestions_have_one_order() {
    let source = "(defn f [] (g)) (defn g [] 1)";
    for _ in 0..8 {
        assert_eq!(suggestions(source), ["f", "*", "+"]);
    }
}
