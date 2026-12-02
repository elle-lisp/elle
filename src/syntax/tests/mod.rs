// audited: 2026-12-01
//! Tests for syntax nodes: construction, scopes and expansion. The printed
//! form has tests of its own, in `display`.
//!
//! docs/impl/syntax.md

use super::*;

mod convert;
mod display;
mod messages;
mod region;
pub(crate) mod units;

/// A heap and arena for a test that builds nodes by hand. Keep the returned
/// `SyntaxHeap` alive for as long as the nodes.
fn arena() -> (SyntaxHeap, SyntaxArena) {
    SyntaxHeap::with_arena()
}

/// An expander over `vm`'s heap, with a fresh working arena.
fn expander_on(vm: &mut crate::vm::VM) -> (Expander, SyntaxArena) {
    let arena = SyntaxArena::mint(vm.heap());
    let mut e = Expander::on_vm(vm);
    e.set_arena(arena);
    (e, arena)
}

#[test]
fn test_syntax_construction() {
    let span = Span::new(0, 5, 1, 1);
    let syntax = Syntax::new(SyntaxKind::Int(42), span);
    assert_eq!(syntax.scopes().len(), 0);
    assert_eq!(syntax.span.start, 0);
    assert_eq!(syntax.span.end, 5);
}

#[test]
fn test_syntax_with_scopes() {
    let (_home, a) = arena();
    let span = Span::new(0, 5, 1, 1);
    let syntax = Syntax::symbol_scoped(&a, "x", span, &[ScopeId::test(1), ScopeId::test(2)]);
    assert_eq!(syntax.scopes().len(), 2);
    assert_eq!(syntax.scopes()[0], ScopeId::test(1));
    assert_eq!(syntax.scopes()[1], ScopeId::test(2));
}

#[test]
fn test_add_scope() {
    let (_home, a) = arena();
    let span = Span::new(0, 5, 1, 1);
    let mut syntax = Syntax::symbol(&a, "x", span);
    assert_eq!(syntax.scopes().len(), 0);

    syntax.add_scope(&a, ScopeId::test(1));
    assert_eq!(syntax.scopes().len(), 1);
    assert_eq!(syntax.scopes()[0], ScopeId::test(1));

    // Adding same scope again should not duplicate
    syntax.add_scope(&a, ScopeId::test(1));
    assert_eq!(syntax.scopes().len(), 1);

    // Adding different scope should work
    syntax.add_scope(&a, ScopeId::test(2));
    assert_eq!(syntax.scopes().len(), 2);
}

#[test]
fn test_is_symbol() {
    let (_home, a) = arena();
    let syntax = Syntax::symbol(&a, "foo", Span::new(0, 5, 1, 1));
    assert!(syntax.is_symbol("foo"));
    assert!(!syntax.is_symbol("bar"));
}

#[test]
fn test_as_symbol() {
    let (_home, a) = arena();
    let syntax = Syntax::symbol(&a, "foo", Span::new(0, 5, 1, 1));
    assert_eq!(syntax.as_symbol(), Some("foo"));
}

#[test]
fn test_as_list() {
    let (_home, a) = arena();
    let span = Span::new(0, 5, 1, 1);
    let items = [
        Syntax::symbol(&a, "a", span),
        Syntax::new(SyntaxKind::Int(1), span),
    ];
    let syntax = Syntax::list(&a, &items, span);

    let list = syntax.as_list();
    assert!(list.is_some());
    assert_eq!(list.unwrap().len(), 2);
}

#[test]
fn test_expander_fresh_scope() {
    let mut vm = crate::vm::VM::new();
    let (mut expander, _a) = expander_on(&mut vm);
    let scope1 = expander.fresh_scope();
    let scope2 = expander.fresh_scope();
    assert_ne!(scope1, scope2);
    // An expander no compile began a unit on still mints under a tag of its
    // own, from zero, and never the primitive scope.
    assert_eq!((scope1.count(), scope2.count()), (0, 1));
    assert_ne!(scope1, ScopeId::PRIMITIVE);
}

#[test]
fn test_expander_no_macros() {
    let mut symbols = crate::symbol::SymbolTable::new();
    let mut vm = crate::vm::VM::new();
    let _signals = crate::primitives::register_primitives(&mut vm, &mut symbols);
    let (mut expander, _a) = expander_on(&mut vm);
    let span = Span::new(0, 5, 1, 1);
    let syntax = Syntax::new(SyntaxKind::Int(42), span);
    let result = expander.expand(syntax, &mut symbols, &mut vm);
    assert!(result.is_ok());
    assert_eq!(result.unwrap().to_string(), "42");
}

/// Sequence literals pass through expansion with their kind intact.
#[test]
fn test_expander_expands_sequence_literals() {
    let mut symbols = crate::symbol::SymbolTable::new();
    let mut vm = crate::vm::VM::new();
    let _signals = crate::primitives::register_primitives(&mut vm, &mut symbols);
    let (mut expander, a) = expander_on(&mut vm);
    let span = Span::new(0, 10, 1, 1);
    let ints = [
        Syntax::new(SyntaxKind::Int(1), span),
        Syntax::new(SyntaxKind::Int(2), span),
    ];
    let call = [
        Syntax::symbol(&a, "+", span),
        Syntax::new(SyntaxKind::Int(1), span),
        Syntax::new(SyntaxKind::Int(2), span),
    ];

    let cases: [(SyntaxKind, &str); 3] = [
        (SyntaxKind::List(a.nodes(&call)), "(+ 1 2)"),
        (SyntaxKind::Array(a.nodes(&ints)), "[1 2]"),
        (SyntaxKind::ArrayMut(a.nodes(&ints)), "@[1 2]"),
    ];
    for (kind, expected) in cases {
        let expanded = expander
            .expand(Syntax::new(kind, span), &mut symbols, &mut vm)
            .expect("expansion succeeds");
        assert_eq!(expanded.to_string(), expected);
    }
}

#[test]
fn test_expander_quote_not_expanded() {
    let mut symbols = crate::symbol::SymbolTable::new();
    let mut vm = crate::vm::VM::new();
    let _signals = crate::primitives::register_primitives(&mut vm, &mut symbols);
    let (mut expander, a) = expander_on(&mut vm);
    let span = Span::new(0, 5, 1, 1);
    let syntax = Syntax::quote(&a, Syntax::symbol(&a, "x", span), span);
    let result = expander.expand(syntax, &mut symbols, &mut vm);
    assert!(result.is_ok());
    assert_eq!(result.unwrap().to_string(), syntax.to_string());
}

/// Define the macro `name` on `expander`, whose parameter list is the names
/// `params`, born in `a`.
fn define(
    expander: &mut Expander,
    symbols: &mut crate::symbol::SymbolTable,
    a: &SyntaxArena,
    name: &str,
    params: &[&str],
    template: Syntax,
) {
    let params = MacroParams::symbols(a, params, template.span);
    expander.define_macro(symbols, name, params, template);
}

#[test]
fn test_macro_definition_and_expansion() {
    crate::value::arena::with_test_region(|| {
        let mut symbols = crate::symbol::SymbolTable::new();
        let mut vm = crate::vm::VM::new();
        let _signals = crate::primitives::register_primitives(&mut vm, &mut symbols);
        let (mut expander, a) = expander_on(&mut vm);
        // Seed `eval_meta` (primitive metadata) so compiling the macro's
        // transformer body resolves primitives, as a `CompileCtx` does when
        // it builds its expander. A bare expander starts with it empty.
        expander.set_eval_meta(crate::primitives::build_primitive_meta(&mut symbols));
        let span = Span::new(0, 5, 1, 1);

        // Define a simple macro: (defmacro double (x) `(+ ,x ,x))
        let unquoted_x = Syntax::new(
            SyntaxKind::Unquote(a.node(Syntax::symbol(&a, "x", span))),
            span,
        );
        let body = Syntax::list(
            &a,
            &[Syntax::symbol(&a, "+", span), unquoted_x, unquoted_x],
            span,
        );
        let template = Syntax::new(SyntaxKind::Quasiquote(a.node(body)), span);

        define(&mut expander, &mut symbols, &a, "double", &["x"], template);

        // Expand (double 5)
        let call = Syntax::list(
            &a,
            &[
                Syntax::symbol(&a, "double", span),
                Syntax::new(SyntaxKind::Int(5), span),
            ],
            span,
        );

        let result = expander.expand(call, &mut symbols, &mut vm);
        assert!(result.is_ok());
        // The result should be (+ 5 5)
        assert_eq!(result.unwrap().to_string(), "(+ 5 5)");
    });
}

/// The count comes from the transformer the first call compiles, so the check
/// compiles it and needs the region a compile allocates in.
#[test]
fn test_macro_arity_check() {
    crate::value::arena::with_test_region(|| {
        let mut symbols = crate::symbol::SymbolTable::new();
        let mut vm = crate::vm::VM::new();
        let _signals = crate::primitives::register_primitives(&mut vm, &mut symbols);
        let (mut expander, a) = expander_on(&mut vm);
        expander.set_eval_meta(crate::primitives::build_primitive_meta(&mut symbols));
        let span = Span::new(0, 5, 1, 1);

        let template = Syntax::symbol(&a, "x", span);
        define(&mut expander, &mut symbols, &a, "single", &["x"], template);

        // Try to call with wrong arity
        let call = Syntax::list(
            &a,
            &[
                Syntax::symbol(&a, "single", span),
                Syntax::new(SyntaxKind::Int(1), span),
                Syntax::new(SyntaxKind::Int(2), span),
            ],
            span,
        );

        let result = expander.expand(call, &mut symbols, &mut vm);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .message()
            .contains("expects 1 arguments, got 2"));
    });
}

#[test]
fn test_span_merge() {
    let span1 = Span::new(0, 5, 1, 1);
    let span2 = Span::new(10, 15, 2, 5);
    let merged = span1.merge(&span2);

    assert_eq!(merged.start, 0);
    assert_eq!(merged.end, 15);
    assert_eq!(merged.line, 1);
}

#[test]
fn test_span_with_file() {
    let span = Span::new(0, 5, 1, 1).with_file("test.el");
    assert_eq!(span.file(), Some("test.el"));
    assert_eq!(span.to_string(), "test.el:1:1");
}

#[test]
fn test_span_synthetic() {
    let span = Span::synthetic();
    assert_eq!(span.start, 0);
    assert_eq!(span.end, 0);
    assert_eq!(span.line, 0);
    assert_eq!(span.col, 0);
    assert_eq!(span.file(), None);
}
