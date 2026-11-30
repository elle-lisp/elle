// audited: 2026-11-30
//! How the expander walks a list, an array, a struct or a set literal, mutable or not.
//!
//! src/syntax/expand/overview.md

use super::*;

/// Each form holds a call of `two`, a macro whose expansion is `2`, beside
/// the text the form expands to. Every element expands, and the node keeps
/// its kind and its element order. The last form nests three kinds.
const CASES: [(&str, &str); 9] = [
    ("(f (two))", "(f 2)"),
    ("((two) 1)", "(2 1)"),
    ("[(two) 1]", "[2 1]"),
    ("@[(two) 1]", "@[2 1]"),
    ("{:a (two)}", "{:a 2}"),
    ("@{:a (two)}", "@{:a 2}"),
    ("|(two) 1|", "|2 1|"),
    ("@|(two) 1|", "@|2 1|"),
    ("[@{:a |(two)|}]", "[@{:a |2|}]"),
];

/// Run `check` on the `two` expander and each case's form, read and stamped
/// with a file scope.
fn each_case(mut check: impl FnMut(&str, Syntax, Syntax, &str)) {
    crate::value::arena::with_test_region(|| {
        let (mut expander, mut symbols, mut vm, arena) = setup();
        let def = read_syntax(arena, "(defmacro two () 2)", "<test>").unwrap();
        expander.expand(def, &mut symbols, &mut vm).unwrap();
        for (text, want) in CASES {
            let read = read_syntax(arena, text, "<test>").unwrap();
            let form = expander.stamp_file_scope(read);
            let out = expander.expand(form, &mut symbols, &mut vm).unwrap();
            check(text, form, out, want);
        }
    });
}

#[test]
fn a_sequence_literal_expands_each_element_and_keeps_its_kind() {
    // The counter-factual is a walk that rebuilds every sequence as a list,
    // or that skips one kind: the text then reads `(2 1)` or `@[(two) 1]`.
    each_case(|text, _, out, want| assert_eq!(out.to_string(), want, "{text}"));
}

#[test]
fn a_rebuilt_sequence_keeps_its_span_and_scopes() {
    // The counter-factual is a rebuild through `Syntax::new`, which drops the
    // file scope, so the analyzer no longer resolves the node's names.
    each_case(|text, form, out, _| {
        assert_eq!(out.span, form.span, "{text}");
        assert!(!form.scopes().is_empty(), "{text}: the stamp gave a scope");
        assert_eq!(out.scopes(), form.scopes(), "{text}");
    });
}
