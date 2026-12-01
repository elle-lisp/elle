// audited: 2026-11-30
//! Tests for the printed form of a syntax node: the text the reader reads back
//! to the same node, under every lexicon that reads it again.
//!
//! docs/impl/syntax.md
//! docs/impl/lexicon.md

use super::*;

#[test]
fn test_display_nil() {
    let span = Span::new(0, 3, 1, 1);
    let syntax = Syntax::new(SyntaxKind::Nil, span);
    assert_eq!(syntax.to_string(), "nil");
}

#[test]
fn test_display_bool() {
    let span = Span::new(0, 2, 1, 1);
    let true_syntax = Syntax::new(SyntaxKind::Bool(true), span);
    let false_syntax = Syntax::new(SyntaxKind::Bool(false), span);
    assert_eq!(true_syntax.to_string(), "true");
    assert_eq!(false_syntax.to_string(), "false");
}

#[test]
fn test_display_int() {
    let span = Span::new(0, 2, 1, 1);
    let syntax = Syntax::new(SyntaxKind::Int(42), span);
    assert_eq!(syntax.to_string(), "42");
}

#[test]
fn test_display_float() {
    let span = Span::new(0, 3, 1, 1);
    let syntax = Syntax::new(SyntaxKind::Float(std::f64::consts::PI), span);
    assert_eq!(syntax.to_string(), std::f64::consts::PI.to_string());
}

#[test]
fn test_display_float_integral_round_trips() {
    // `Syntax` Display must round-trip through the reader for EVERY literal —
    // most subtly an integral-valued float. `splice_includes` (the WASM
    // full-module path) re-stringifies each user form through this Display and
    // re-reads it. A `Float(7.0)` rendered as the bare integer `7` would
    // re-read as `Int(7)`, and `(type-of 7.0)` would change from :float to
    // :integer. A non-integral float (1.5) cannot show this, because its text
    // already carries a '.', so `test_display_float`'s PI would pass either way.
    let (_home, a) = arena();
    for &v in &[7.0f64, 2.0, 1000.0, -3.0, 1.5, 0.5, 1e21] {
        let text = Syntax::new(SyntaxKind::Float(v), Span::synthetic()).to_string();
        let forms = crate::reader::read_syntax_all(a, &text, "<round-trip>").unwrap();
        assert_eq!(forms.len(), 1, "float {v} displayed as {text:?}");
        match &forms[0].kind {
            SyntaxKind::Float(f) => assert_eq!(*f, v, "value changed round-tripping {text:?}"),
            other => panic!("float {v} displayed as {text:?}, re-read as {other:?} (not a float)"),
        }
    }
}

#[test]
fn test_display_symbol() {
    let (_home, a) = arena();
    let syntax = Syntax::symbol(&a, "foo", Span::new(0, 3, 1, 1));
    assert_eq!(syntax.to_string(), "foo");
}

#[test]
fn test_display_keyword() {
    let (_home, a) = arena();
    let syntax = Syntax::keyword(&a, "key", Span::new(0, 4, 1, 1));
    assert_eq!(syntax.to_string(), ":key");
}

#[test]
fn test_display_string() {
    let (_home, a) = arena();
    let syntax = Syntax::string(&a, "hello", Span::new(0, 5, 1, 1));
    assert_eq!(syntax.to_string(), "\"hello\"");
}

/// A string holding each character a printer can get wrong: a non-ASCII
/// character, both quotes, a backslash, and control characters with and
/// without an escape of their own.
const AWKWARD: &str = "é'\"\\\n\t\r\u{1}\0";

#[test]
fn test_display_string_reads_back_under_every_lexicon() {
    // The printed text is read again, and not always under the lexicon that
    // read the original (docs/impl/lexicon.md). Rust's `escape_default` would
    // write `\u{e9}` for `é` and `\'` for `'`: epoch 12 would read the first
    // as the five characters `u{e9}`, and epoch 13 would refuse the second.
    let (_home, a) = arena();
    let nodes = [
        Syntax::string(&a, AWKWARD, Span::synthetic()),
        Syntax::string_mut(&a, AWKWARD, Span::synthetic()),
    ];
    for node in nodes {
        let text = node.to_string();
        for epoch in [12, crate::epoch::CURRENT_EPOCH] {
            let source = format!("(elle/epoch {epoch})\n{text}");
            let forms = crate::reader::read_syntax_all(a, &source, "<round-trip>").unwrap();
            let read = match &forms[1].kind {
                SyntaxKind::String(s) | SyntaxKind::StringMut(s) => s.to_string(),
                other => panic!("{text} read back as {other:?}"),
            };
            assert_eq!(read, AWKWARD, "epoch {epoch} read {text}");
            assert_eq!(forms[1].kind_label(), node.kind_label(), "{text}");
        }
    }
}

#[test]
fn test_display_string_writes_other_characters_as_themselves() {
    // Only the five escapes every lexicon reads are written as escapes.
    let (_home, a) = arena();
    let syntax = Syntax::string(&a, "é'\u{1}", Span::synthetic());
    assert_eq!(syntax.to_string(), "\"é'\u{1}\"");
}

#[test]
fn test_display_list() {
    let (_home, a) = arena();
    let span = Span::new(0, 10, 1, 1);
    let items = [
        Syntax::symbol(&a, "a", span),
        Syntax::new(SyntaxKind::Int(1), span),
        Syntax::new(SyntaxKind::Int(2), span),
    ];
    let syntax = Syntax::list(&a, &items, span);
    assert_eq!(syntax.to_string(), "(a 1 2)");
}

#[test]
fn test_display_array() {
    let (_home, a) = arena();
    let span = Span::new(0, 10, 1, 1);
    let items = [
        Syntax::new(SyntaxKind::Int(1), span),
        Syntax::new(SyntaxKind::Int(2), span),
    ];
    let syntax = Syntax::array(&a, &items, span);
    assert_eq!(syntax.to_string(), "[1 2]");
}

#[test]
fn test_display_array_mut() {
    let (_home, a) = arena();
    let span = Span::new(0, 10, 1, 1);
    let items = [
        Syntax::new(SyntaxKind::Int(1), span),
        Syntax::new(SyntaxKind::Int(2), span),
    ];
    let syntax = Syntax::new(SyntaxKind::ArrayMut(a.nodes(&items)), span);
    assert_eq!(syntax.to_string(), "@[1 2]");
}

/// Every wrapping kind prints text that reads back as the same text under
/// epochs 20 to 22. The splices print their long forms: epoch 22 reads `;x` as
/// a comment, and epoch 20 reads `...x` as a symbol.
#[test]
fn test_display_wrapping_kinds() {
    let (_home, a) = arena();
    let span = Span::new(0, 5, 1, 1);
    let inner = Syntax::symbol(&a, "x", span);
    let cases: [(WrapCtor, &str); 5] = [
        (SyntaxKind::Quote, "'x"),
        (SyntaxKind::Quasiquote, "`x"),
        (SyntaxKind::Unquote, ",x"),
        (SyntaxKind::UnquoteSplicing, "(unquote-splicing x)"),
        (SyntaxKind::Splice, "(splice x)"),
    ];
    for (make, expected) in cases {
        let text = Syntax::new(make(a.node(inner)), span).to_string();
        assert_eq!(text, expected);
        for epoch in 20..=22 {
            let source = format!("(elle/epoch {epoch})\n{text}");
            let forms = crate::reader::read_syntax_all(a, &source, "<round-trip>").unwrap();
            assert_eq!(forms[1].to_string(), text, "epoch {epoch}");
        }
    }
}
