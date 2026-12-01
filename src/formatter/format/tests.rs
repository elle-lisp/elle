// audited: 2026-11-30
//! Tests for the text the doc generator prints for a node with no source text
//! to copy, and for a prefix whose source wrote it.
//!
//! docs/fmt.md
//! docs/impl/lexicon.md

use super::*;
use crate::epoch::CURRENT_EPOCH;
use crate::syntax::{Span, Syntax, SyntaxHeap};

/// A string holding each character a printer can get wrong: a non-ASCII
/// character, both quotes, a backslash, and control characters with and
/// without an escape of their own.
const AWKWARD: &str = "é'\"\\\n\t\r\u{1}\0";

/// The text the formatter prints for `syntax` alone, with no source to copy.
fn printed(syntax: Syntax) -> String {
    let node = AnnotatedSyntax::bare(syntax);
    let config = FormatterConfig::default();
    super::super::render::render(&format_forms(&[node], &[], "", &config), &config)
}

#[test]
fn a_string_with_no_source_text_prints_a_literal_every_lexicon_reads_back() {
    // A span outside the source sends a string node to the fallback. It used
    // Rust's `escape_default`, which writes `\u{e9}` for `é` and `\'` for
    // `'`: epoch 12 reads the first as `u{e9}`, and epoch 13 refuses the
    // second.
    let (_home, a) = SyntaxHeap::with_arena();
    let text = printed(Syntax::string(&a, AWKWARD, Span::synthetic()));
    for epoch in [12, CURRENT_EPOCH] {
        let source = format!("(elle/epoch {epoch})\n{text}");
        let forms = crate::reader::read_syntax_all(a, &source, "<fallback>").unwrap();
        assert!(
            matches!(&forms[1].kind, SyntaxKind::String(s) if *s == AWKWARD),
            "epoch {epoch} read {text:?} as {:?}",
            forms[1].kind
        );
    }
}

#[test]
fn a_mutable_string_with_no_source_text_keeps_its_prefix() {
    let (_home, a) = SyntaxHeap::with_arena();
    assert_eq!(
        printed(Syntax::string_mut(&a, "é'", Span::synthetic())),
        "@\"é'\""
    );
}

#[test]
fn a_splice_with_no_source_text_takes_the_current_spelling() {
    let (_home, a) = SyntaxHeap::with_arena();
    let symbol = Syntax::symbol(&a, "x", Span::synthetic());
    let x = a.node(symbol);
    let config = FormatterConfig::default();
    for (kind, want) in [
        (SyntaxKind::Splice(x), "...x"),
        (SyntaxKind::UnquoteSplicing(x), ",...x"),
    ] {
        // The attachment pass gives a prefixed node its form as a child.
        let mut node = AnnotatedSyntax::bare(Syntax::new(kind, Span::synthetic()));
        node.children.push(AnnotatedSyntax::bare(symbol));
        let doc = format_forms(&[node], &[], "", &config);
        assert_eq!(super::super::render::render(&doc, &config), want);
    }
}

#[test]
fn a_prefix_keeps_the_spelling_its_source_wrote() {
    // `elle fmt --no-epoch` leaves a file at the epoch it declares, so each
    // prefix keeps that epoch's spelling. The current spelling would turn an
    // epoch-20 splice into a symbol.
    for source in [
        "(elle/epoch 20)\n(f ;xs `(a ,;ys))\n",
        "(elle/epoch 21)\n(f ...xs `(a ,...ys))\n",
        "(f ...xs `(a ,...ys) (splice zs))\n",
    ] {
        let config = FormatterConfig::default();
        assert_eq!(
            crate::formatter::format_code(source, &config).unwrap(),
            source
        );
    }
}
