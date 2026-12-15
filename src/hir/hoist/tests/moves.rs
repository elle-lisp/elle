// audited: 2026-12-12
//! What the hoist moves out of a function or a loop, and the `let` at the root it lands in.
//!
//! docs/impl/hoist.md
//!
//! The counter-factual for each: a pass that moved only a loop's constants
//! leaves a function's literal in the function, built again on every call,
//! and builds no `let` at the root.

use super::*;

#[test]
fn a_string_in_a_fn_body_moves_to_a_let_at_the_root() {
    let (hir, _) = hoisted(r#"(fn [x] (f x "a separator"))"#);
    assert_eq!(
        moved_strings(&hir),
        ["a separator"],
        "the string is the root let's init"
    );
    assert!(
        strings_in_fns(&hir).is_empty(),
        "no string is left in the fn"
    );
}

#[test]
fn the_moved_binding_is_immutable_and_needs_no_cell() {
    let (hir, arena) = hoisted(r#"(fn [x] (f x "a separator"))"#);
    let b = moved_string(&hir, "a separator").expect("the string moved");
    let inner = arena.get(b);
    assert!(inner.is_immutable, "the binding is immutable");
    assert!(!inner.is_prebound, "and bound before anything reads it");
    assert!(!inner.needs_capture(), "so a closure holds its value");
}

#[test]
fn a_string_in_a_loop_in_a_fn_moves_to_the_root() {
    let (hir, _) = hoisted(&in_loop(r#"(f "a separator")"#));
    assert_eq!(moved_strings(&hir), ["a separator"]);
    assert!(
        strings_in_loops(&hir).is_empty(),
        "no string is left in the loop"
    );
    assert!(strings_in_fns(&hir).is_empty(), "nor in the fn");
}

#[test]
fn a_string_in_a_loop_outside_every_fn_moves_to_the_root() {
    let (hir, _) =
        hoisted(r#"(begin (var i 0) (while (%lt i 3) (f "a separator") (assign i (%add i 1))) i)"#);
    assert_eq!(moved_strings(&hir), ["a separator"]);
    assert!(strings_in_loops(&hir).is_empty());
}

#[test]
fn a_nested_loops_constants_move_to_the_root() {
    let (hir, _) = hoisted(
        r#"(fn [n] (var i 0)
             (while (%lt i n)
               (f "the outer text")
               (let [@j 0]
                 (while (%lt j n) (g "the inner text") (assign j (%add j 1))))
               (assign i (%add i 1)))
             i)"#,
    );
    let mut moved = moved_strings(&hir);
    moved.sort();
    assert_eq!(moved, ["the inner text", "the outer text"]);
    assert!(strings_in_fns(&hir).is_empty());
}

#[test]
fn a_nested_fns_constant_moves_to_the_root() {
    let (hir, _) = hoisted(r#"(fn [] (fn [x] (f x "a zed string")))"#);
    assert_eq!(moved_strings(&hir), ["a zed string"]);
    assert!(strings_in_fns(&hir).is_empty());
}

#[test]
fn an_immutable_quoted_datum_moves() {
    let (hir, _) = hoisted(r#"(fn [] (f '(1 "a first text" [2])))"#);
    let moved = moved(&hir);
    assert_eq!(moved.len(), 1);
    assert!(matches!(moved[0].kind, HirKind::QuoteConst(_)));
}

#[test]
fn a_silent_collection_literal_of_constants_moves_whole() {
    for (form, ctor) in [
        (r#"|"|" "-"|"#, "set"),
        (r#"["a first text" 1 :k]"#, "array"),
        (r#"{:k "v" "s" 2}"#, "struct"),
        ("b[1 2 3]", "bytes"),
        (r#"[["a first text"] |"b second text"|]"#, "array"),
    ] {
        let (hir, arena) = hoisted(&format!("(fn [] (f {form}))"));
        let moved = moved(&hir);
        assert_eq!(moved.len(), 1, "{form}: one constant moves");
        assert_eq!(
            callee(moved[0], &arena),
            Some(SymbolId::of(ctor)),
            "{form}: the literal's constructor call moves whole"
        );
        assert_eq!(
            calls_in_fns(&hir, &arena, ctor),
            0,
            "{form}: no constructor call is left in the fn"
        );
        assert!(strings_in_fns(&hir).is_empty(), "{form}: nor a string");
    }
}

/// The trap: tail marking runs first, so a literal a function returns carries
/// the tail mark into the root `let`. As a tail call there it releases every
/// constant bound before it, and each later read finds freed memory.
#[test]
fn a_literal_a_fn_returns_moves_as_no_tail_call() {
    let source = r#"(fn [] ["x" "y"])"#;
    fn tail_marked(hir: &Hir, arena: &BindingArena) -> bool {
        let mut found = matches!(hir.kind, HirKind::Call { is_tail: true, .. })
            && callee(hir, arena) == Some(SymbolId::of("array"));
        hir.for_each_child(|c| found |= tail_marked(c, arena));
        found
    }
    let (before, arena, _) = HirFixture::new().stage(Stage::Functional).build(source);
    assert!(
        tail_marked(&before, &arena),
        "before the hoist, the fn returns the literal by a tail call"
    );
    let (hir, _) = hoisted(source);
    let moved = moved(&hir);
    assert_eq!(moved.len(), 1, "the literal moves");
    assert!(
        matches!(moved[0].kind, HirKind::Call { is_tail: false, .. }),
        "a let init is no tail position, so the moved call is no tail call"
    );
}

#[test]
fn a_constant_a_yield_reads_moves() {
    let (hir, _) = hoisted(r#"(fn [] (emit :yield "a tick message"))"#);
    assert_eq!(
        moved_strings(&hir),
        ["a tick message"],
        "only a raise keeps its constants"
    );
}

#[test]
fn a_fn_inside_a_raise_moves_its_constants() {
    let (hir, _) = hoisted(r#"(fn [x] (if x (emit :error [(fn [] (f "a zed string"))]) nil))"#);
    assert_eq!(
        moved_strings(&hir),
        ["a zed string"],
        "the raise builds the fn once, and the fn reads its string on each call"
    );
}

#[test]
fn every_moved_binding_is_one_root_let() {
    let (hir, _) = hoisted(
        r#"(begin (fn [] (f "a first text" "b second text")) (fn [] (g |"c third text"|)))"#,
    );
    assert!(root_let(&hir).is_some(), "one let wraps the root");
    let mut moved = moved_strings(&hir);
    moved.sort();
    assert_eq!(moved, ["a first text", "b second text", "c third text"]);
}
