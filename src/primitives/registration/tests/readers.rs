// audited: 2026-12-30
//! Each reader of the primitive tables names every definition the build registers, the libffi natives included.
//!
//! docs/cookbook/primitives.md
//!
//! The counter-factual is a reader that walks `ALL_TABLES` alone. It omits
//! `ffi/call`, `ffi/callback` and `ffi/callback-free`, which a build with the
//! `ffi` feature registers from a table of their own.

use super::super::canonical_defs;
use std::collections::HashSet;

/// The names of the canonical defs that `named` lacks.
fn missing(named: &HashSet<String>) -> Vec<&'static str> {
    canonical_defs()
        .map(|def| def.name)
        .filter(|name| !named.contains(*name))
        .collect()
}

#[test]
fn compile_primitives_names_every_definition() {
    let mut rt = crate::runtime::Runtime::new();
    let (vm, symbols, cctx) = rt.parts();
    let source = r#"(string/join (map (fn [p] (get p :name)) (compile/primitives)) " ")"#;
    let answer =
        crate::pipeline::eval_all(source, symbols, vm, cctx, "<test>").expect("the names join");
    let named = answer
        .with_string(|names| names.split(' ').map(str::to_string).collect())
        .expect("a string of names");
    assert_eq!(missing(&named), Vec::<&str>::new());
}

#[test]
fn help_names_every_definition() {
    let named = crate::primitives::docs::help_text()
        .split([' ', ',', '\n'])
        .map(str::to_string)
        .collect();
    assert_eq!(missing(&named), Vec::<&str>::new());
}

#[test]
fn the_lint_knows_the_arity_of_every_spelling() {
    let unknown: Vec<&str> = canonical_defs()
        .flat_map(|def| def.names().map(move |name| (name, def.arity)))
        .filter(|(name, arity)| crate::lint::rules::builtin_arity(name) != Some(*arity))
        .map(|(name, _)| name)
        .collect();
    assert_eq!(unknown, Vec::<&str>::new());
}
