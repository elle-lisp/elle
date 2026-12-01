// audited: 2026-12-01
//! Which match scrutinees take a view step: one whose type inference proves takes none, and an unproven one keeps it.
//!
//! docs/macros/syntax.md

use super::*;

/// The `SyntaxView` instructions in every function `src` compiles to, through
/// the whole pipeline, so the lowerer reads the types inference proved.
fn views_in(src: &str) -> usize {
    let mut symbols = crate::symbol::SymbolTable::new();
    let mut cctx = crate::pipeline::CompileCtx::new(&mut symbols);
    let module = crate::pipeline::compile_file_to_lir(src, &mut symbols, &mut cctx, "<test>", 0)
        .expect("the source compiles");
    count_in_module(&module, |i| matches!(i, InstrRef::SyntaxView { .. }))
}

/// A `type-of` result is proven a keyword, so the switch on it tests the
/// value itself. The counter-factual is the view step the tree took before
/// each switch, one per call of the function, though no keyword is a syntax
/// object.
#[test]
fn a_proven_scrutinee_takes_no_view() {
    let src = "(def f (fn [x] (match (%type-of x) :integer 1 :float 2 _ 3))) f";
    assert_eq!(views_in(src), 0, "{src}");
}

/// A parameter no call proves is unknown, and may be a syntax object, so its
/// switch keeps the view. Without this test, a lowering that skipped every
/// view would pass the one above and break every macro that matches a node.
#[test]
fn an_unproven_scrutinee_keeps_its_view() {
    let src = "(def f (fn [x] (match x :integer 1 :float 2 _ 3))) f";
    assert_eq!(views_in(src), 1, "{src}");
}

/// A guard that may suspend sends the match to the sequential lowering, where
/// each arm's literal tests the scrutinee through a pattern of its own. The
/// counter-factual is that path taking a view per literal arm, which the
/// decision-tree test above does not reach.
#[test]
fn a_proven_scrutinee_takes_no_view_in_the_sequential_match() {
    let src = "(def f (fn [x] (match (%type-of x) \
               :integer when (emit :yield true) 1 :float 2 _ 3))) f";
    assert_eq!(views_in(src), 0, "{src}");
}

/// The sequential lowering keeps the view of an unproven scrutinee, one for
/// each of its two literal arms.
#[test]
fn an_unproven_scrutinee_keeps_its_view_in_the_sequential_match() {
    let src = "(def f (fn [x] (match x :integer when (emit :yield true) 1 :float 2 _ 3))) f";
    assert_eq!(views_in(src), 2, "{src}");
}
