// audited: 2026-11-30
//! The reader prefixes `'x`, `` `x ``, `,x`, `...x` and `,...x`, each printed
//! as its source spelled it.
//!
//! docs/fmt.md
//! docs/impl/lexicon.md

use super::super::forms::parens;
use super::{format_annotated, AnnotatedSyntax, Doc, FormatterConfig, SyntaxKind};
use crate::epoch::rules::{Lexicon, Splice};

/// Format a node the reader builds from a prefix, or from the list its source
/// wrote, such as `(quote x)`.
///
/// The reader builds one node for both spellings (docs/impl/syntax.md), so
/// the source text under the node's span decides which one prints. A prefix
/// prints as its source wrote it, since a splice is spelled per epoch
/// (docs/impl/lexicon.md). A node with no source text takes the current
/// spelling. If the inner form breaks, the prefix stays on the line of its
/// first element.
pub(super) fn format_prefixed(
    node: &AnnotatedSyntax,
    source: &str,
    config: &FormatterConfig,
) -> Doc {
    // Every spelling of each prefix, the current one first.
    let splices = [Lexicon::current().splice, Splice::Semicolon, Splice::Dots]
        .map(|s| s.spelling().to_string());
    let (spellings, name) = match node.syntax.kind {
        SyntaxKind::Quote(_) => (vec!["'".to_string()], "quote"),
        SyntaxKind::Quasiquote(_) => (vec!["`".to_string()], "quasiquote"),
        SyntaxKind::Unquote(_) => (vec![",".to_string()], "unquote"),
        SyntaxKind::UnquoteSplicing(_) => (
            splices.iter().map(|s| format!(",{s}")).collect(),
            "unquote-splicing",
        ),
        SyntaxKind::Splice(_) => (splices.to_vec(), "splice"),
        _ => unreachable!("format_prefixed takes a prefixed node"),
    };
    let start = node.syntax.span.start as usize;
    let rest = source.get(start..).unwrap_or("");
    let prefix = spellings
        .iter()
        .find(|s| rest.starts_with(s.as_str()))
        .unwrap_or(&spellings[0]);
    if node.children.is_empty() {
        return Doc::text(prefix);
    }

    let inner = format_annotated(&node.children[0], source, config);
    if rest.starts_with('(') {
        return parens(Doc::concat([Doc::text(format!("{name} ")), inner]));
    }
    Doc::concat([Doc::text(prefix), inner])
}
