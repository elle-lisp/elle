// audited: 2026-12-01
//! What the prelude's macros expand to, where the shape of the expansion is the claim.
//!
//! src/syntax/expand/overview.md

use super::*;

/// `each` places its body once, in one loop that dispatches on the sequence's
/// type at each step. Counter-factual: the macro spliced the body into an arm
/// per sequence family, so a body at nesting depth n compiled 4^n times, and
/// six nested loops in a function never called took seconds to compile.
#[test]
fn each_places_its_body_once() {
    crate::value::arena::with_test_region(|| {
        let (mut expander, mut symbols, mut vm, arena) = setup();
        expander.load_prelude(&mut symbols, &mut vm).unwrap();
        let form = read_syntax(arena, "(each x in xs (body-marker x))", "<test>").unwrap();
        let expanded = expander
            .expand(form, &mut symbols, &mut vm)
            .unwrap()
            .to_string();
        assert_eq!(
            expanded.matches("body-marker").count(),
            1,
            "the body appears once: {expanded}"
        );
    });
}
