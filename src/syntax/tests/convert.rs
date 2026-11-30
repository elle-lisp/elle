// audited: 2026-11-30
//! A quoting form becomes, as data, the list its head names.
//!
//! docs/impl/syntax.md

use crate::syntax::{Span, Syntax, SyntaxHeap, SyntaxKind, WrapCtor};

/// Each wrapping kind names the head of the list it becomes as data. The
/// counter-factual is a name the reader's rule disagrees with: `SyntaxKind::list`
/// builds the kind back from that list, for every form but the splice.
#[test]
fn a_quoting_form_names_the_head_of_its_list() {
    let (_home, a) = SyntaxHeap::with_arena();
    let span = Span::synthetic();
    let inner = Syntax::symbol(&a, "x", span);
    let cases: [(WrapCtor, &str); 5] = [
        (SyntaxKind::Quote, "quote"),
        (SyntaxKind::Quasiquote, "quasiquote"),
        (SyntaxKind::Unquote, "unquote"),
        (SyntaxKind::UnquoteSplicing, "unquote-splicing"),
        (SyntaxKind::Splice, "splice"),
    ];
    for (make, name) in cases {
        assert_eq!(make(a.node(inner)).quoting_name(), Some(name));
        let spelled = SyntaxKind::list(a.nodes(&[Syntax::symbol(&a, name, span), inner]));
        let expected = if name == "splice" { None } else { Some(name) };
        assert_eq!(spelled.quoting_name(), expected, "the list ({name} x)");
    }
    let others = [
        SyntaxKind::Int(1),
        SyntaxKind::List(a.nodes(&[inner])),
        SyntaxKind::Bytes(a.nodes(&[])),
        SyntaxKind::SyntaxLiteral(a.node(inner)),
    ];
    for kind in others {
        assert_eq!(kind.quoting_name(), None, "{kind:?}");
    }
}
