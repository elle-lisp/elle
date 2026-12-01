// audited: 2026-11-30
//! A syntax tree in a parcel: every kind, span and scope set arrives, a syntax literal's child included.
//!
//! docs/impl/syntax.md
//! docs/impl/send/parcel.md

use super::*;
use crate::syntax::{ScopeId, Span, Syntax, SyntaxArena, SyntaxKind};
use crate::value::heap::{deref, HeapObject};

/// The tree a syntax value holds.
fn tree_of(v: Value) -> &'static Syntax {
    let HeapObject::Syntax { syntax, .. } = (unsafe { deref(v) }) else {
        panic!("the root is not syntax");
    };
    syntax
}

// A node's payloads are pointers into its region, so the tree arrives whole
// only if the pages move with it. The sender's heap is dropped before the
// attach, so a tree still pointing into it reads freed pages.
//
// The trap is the syntax literal. `SyntaxKind::children` reports it as
// childless, because the scope walks must not enter it, so a copy written on
// that walk carries the node and drops the symbol inside it.
#[test]
fn a_syntax_tree_crosses_a_parcel_whole() {
    let span = Span::new(3, 9, 2, 5).with_file("parcel-syntax.lisp");
    let mut src = traited_heap();
    let region = src.new_runtime_region();
    let arena = SyntaxArena::new(&mut src, region);
    let scoped = Syntax::symbol_scoped(&arena, "x", span, &[ScopeId::test(7), ScopeId::test(11)]);
    let captured = Syntax::symbol_scoped(&arena, "it", span, &[ScopeId::test(4)]);
    let tree = Syntax::list(
        &arena,
        &[
            Syntax::string(&arena, "text", span),
            Syntax::new(SyntaxKind::Quasiquote(arena.node(scoped)), span),
            Syntax::new(SyntaxKind::SyntaxLiteral(arena.node(captured)), span),
        ],
        span,
    );
    let root = build::syntax(&mut src, tree, region);
    let parcel = parcel_of(&mut src, &SymbolTable::new(), root);
    drop(src);

    let mut dst = traited_heap();
    let got = attach(parcel, &mut dst, &mut SymbolTable::new());
    let back = tree_of(got.root);
    assert_eq!(back.span, span);
    assert_eq!(back.span.file(), Some("parcel-syntax.lisp"));
    let items = back.as_list().expect("a list");
    assert_eq!(items.len(), 3);
    assert!(matches!(items[0].kind, SyntaxKind::String(s) if s.as_str() == "text"));
    let SyntaxKind::Quasiquote(child) = items[1].kind else {
        panic!("expected a quasiquote");
    };
    assert_eq!(child.as_symbol(), Some("x"));
    assert_eq!(child.scopes(), &[ScopeId::test(7), ScopeId::test(11)]);
    let SyntaxKind::SyntaxLiteral(child) = items[2].kind else {
        panic!("expected a syntax literal");
    };
    assert_eq!(child.as_symbol(), Some("it"));
    assert_eq!(child.scopes(), &[ScopeId::test(4)]);
    dst.decref_region_if_present(region_of(&got));
}
