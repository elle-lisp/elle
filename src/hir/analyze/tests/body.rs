// audited: 2026-12-01
//! The rules a function body holds its `def` forms to: placement, redefinition, mutability, and a read before the first `def`.
//!
//! docs/bindings.md

use super::*;

// Counter-factual: a function body rejected the second def as a duplicate.
#[test]
fn fn_body_redefinition_is_a_new_binding() {
    // (fn [] (def x 1) (def x 2) x) — each def makes its own binding, and the
    // read after the second resolves to it.
    let mut symbols = SymbolTable::new();
    let mut arena = BindingArena::new();
    let mut analyzer = Analyzer::new(&mut symbols, &mut arena);
    let syntax = make_list(vec![
        make_symbol("fn"),
        make_list(vec![]),
        make_list(vec![make_symbol("def"), make_symbol("x"), make_int(1)]),
        make_list(vec![make_symbol("def"), make_symbol("x"), make_int(2)]),
        make_symbol("x"),
    ]);
    let result = analyzer.analyze(&syntax).unwrap();
    let HirKind::Lambda(lambda) = &result.hir.kind else {
        panic!("expected Lambda, got {:?}", result.hir.kind);
    };
    let HirKind::Begin(exprs) = &lambda.body.kind else {
        panic!("expected Begin body, got {:?}", lambda.body.kind);
    };
    let [HirKind::Define { binding: first, .. }, HirKind::Define {
        binding: second, ..
    }, HirKind::Var(read)] = [&exprs[0].kind, &exprs[1].kind, &exprs[2].kind]
    else {
        panic!("expected two Defines and a Var, got {:?}", exprs);
    };
    assert_ne!(first, second, "the second def makes a new binding");
    assert_eq!(read, second, "the read after it resolves to the second def");
}

// Counter-factual: the mutability error ended the analysis.
#[test]
fn fn_body_mixed_mutability_is_collected() {
    // (fn [] (def x 1) (def @x 2) x) — every def of a name in one scope
    // agrees on mutability.
    let syntax = make_list(vec![
        make_symbol("fn"),
        make_list(vec![]),
        make_list(vec![make_symbol("def"), make_symbol("x"), make_int(1)]),
        make_list(vec![make_symbol("def"), make_symbol("@x"), make_int(2)]),
        make_symbol("x"),
    ]);
    let error = collected_error(&syntax);
    assert!(error.contains("both mutable and immutable"), "got: {error}");
}

// Counter-factual: the placement error ended the analysis.
#[test]
fn fn_body_misplaced_def_is_collected_and_still_binds() {
    // (fn [c] (if c (def x 1) 2) x) — the def stands in a branch. Its x still
    // binds, so the read after it is no undefined name.
    let syntax = make_list(vec![
        make_symbol("fn"),
        make_list(vec![make_symbol("c")]),
        make_list(vec![
            make_symbol("if"),
            make_symbol("c"),
            make_list(vec![make_symbol("def"), make_symbol("x"), make_int(1)]),
            make_int(2),
        ]),
        make_symbol("x"),
    ]);
    let error = collected_error(&syntax);
    assert!(
        error.contains("a def binds only directly in a body"),
        "got: {error}"
    );
}

#[test]
fn fn_body_hygiene_distinct_scopes_allowed() {
    // (fn [] (def x{3} 1) (def x{} 2) x{}) — macro-introduced define and
    // user define are distinct identities: no error, and the user
    // reference resolves to the user define.
    let mut symbols = SymbolTable::new();
    let mut arena = BindingArena::new();
    let mut analyzer = Analyzer::new(&mut symbols, &mut arena);
    let syntax = make_list(vec![
        make_symbol("fn"),
        make_list(vec![]),
        make_list(vec![
            make_symbol("def"),
            make_symbol_scoped("x", &[3]),
            make_int(1),
        ]),
        make_list(vec![make_symbol("def"), make_symbol("x"), make_int(2)]),
        make_symbol("x"),
    ]);
    let result = analyzer.analyze(&syntax).unwrap();
    let HirKind::Lambda(lambda) = &result.hir.kind else {
        panic!("expected Lambda, got {:?}", result.hir.kind);
    };
    let HirKind::Begin(exprs) = &lambda.body.kind else {
        panic!("expected Begin body, got {:?}", lambda.body.kind);
    };
    let HirKind::Define {
        binding: user_def, ..
    } = exprs[1].kind
    else {
        panic!("expected Define, got {:?}", exprs[1].kind);
    };
    let HirKind::Var(b) = exprs[2].kind else {
        panic!("expected Var, got {:?}", exprs[2].kind);
    };
    assert_eq!(b, user_def, "user ref must see the user define");
}

// Counter-factual: the body bound b before its forms ran, so the read was the
// use-before-init error and not an undefined name.
#[test]
fn fn_body_read_before_def_with_nothing_outside_is_undefined() {
    // ((fn [] (def a b) (def b 7) a)) — b exists from its def onward, and no
    // binding of b exists outside the body.
    let mut symbols = SymbolTable::new();
    let mut arena = BindingArena::new();
    let mut analyzer = Analyzer::new(&mut symbols, &mut arena);
    let syntax = make_list(vec![
        make_symbol("fn"),
        make_list(vec![]),
        make_list(vec![make_symbol("def"), make_symbol("a"), make_symbol("b")]),
        make_list(vec![make_symbol("def"), make_symbol("b"), make_int(7)]),
        make_symbol("a"),
    ]);
    let result = analyzer.analyze(&syntax).unwrap();
    assert!(
        matches!(&result.errors[..], [e] if matches!(&e.kind,
            crate::error::ErrorKind::UndefinedVariable { name, .. } if name == "b")),
        "got: {:?}",
        result.errors
    );
}

// Counter-factual: the read before initialization ended the analysis.
#[test]
fn fn_body_def_reading_its_own_name_directly_is_collected() {
    // ((fn [] (def x 1) (def x x) x)) — the second def's value reads the
    // binding that def makes, which holds no value yet.
    let syntax = make_list(vec![
        make_symbol("fn"),
        make_list(vec![]),
        make_list(vec![make_symbol("def"), make_symbol("x"), make_int(1)]),
        make_list(vec![make_symbol("def"), make_symbol("x"), make_symbol("x")]),
        make_symbol("x"),
    ]);
    let error = collected_error(&syntax);
    assert!(
        error.contains("'x' referenced before its initialization"),
        "got: {error}"
    );
}
// Counter-factual: a qualified name resolved its head with no initialization
// check, so this compiled and `get` raised on nil at run time.
#[test]
fn fn_body_def_reading_its_own_name_through_a_qualified_name_is_collected() {
    // ((fn [m] (def m m:k) m)) — the head of m:k is the binding the def
    // makes, which holds no value yet, and not the parameter.
    let syntax = make_list(vec![
        make_symbol("fn"),
        make_list(vec![make_symbol("m")]),
        make_list(vec![
            make_symbol("def"),
            make_symbol("m"),
            make_symbol("m:k"),
        ]),
        make_symbol("m"),
    ]);
    let error = collected_error(&syntax);
    assert!(
        error.contains("'m' referenced before its initialization"),
        "got: {error}"
    );
}

// Counter-factual: the body's pending b hid the parameter b, so the read was
// a use-before-init error.
#[test]
fn fn_body_read_before_def_finds_the_parameter() {
    // (fn [b] (def a b) (def b 7) a) — the read in a's value comes before the
    // body's def of b, so it resolves to the parameter.
    let mut symbols = SymbolTable::new();
    let mut arena = BindingArena::new();
    let mut analyzer = Analyzer::new(&mut symbols, &mut arena);
    let syntax = make_list(vec![
        make_symbol("fn"),
        make_list(vec![make_symbol("b")]),
        make_list(vec![make_symbol("def"), make_symbol("a"), make_symbol("b")]),
        make_list(vec![make_symbol("def"), make_symbol("b"), make_int(7)]),
        make_symbol("a"),
    ]);
    let result = analyzer.analyze(&syntax).unwrap();
    let HirKind::Lambda(lambda) = &result.hir.kind else {
        panic!("expected Lambda, got {:?}", result.hir.kind);
    };
    let HirKind::Begin(exprs) = &lambda.body.kind else {
        panic!("expected Begin body, got {:?}", lambda.body.kind);
    };
    let HirKind::Define { value, .. } = &exprs[0].kind else {
        panic!("expected Define, got {:?}", exprs[0].kind);
    };
    assert!(
        matches!(value.kind, HirKind::Var(b) if b == lambda.params[0]),
        "a's value reads the parameter, got {:?}",
        value.kind
    );
}
