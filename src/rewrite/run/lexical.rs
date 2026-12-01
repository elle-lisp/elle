// audited: 2026-11-30
//! The token pass of `elle rewrite`: each token whose spelling moved between two
//! lexicons, respelled in place by byte span.
//!
//! docs/impl/lexicon.md

use super::*;

/// Collect edits that respell every token whose spelling differs between
/// `source`'s lexicon and `target` (docs/impl/lexicon.md).
///
/// `desugared` names the tokens a `MigrationRule::Desugar` owns. Those are
/// exactly the tokens `respell` refuses — the target lexicon has no bytes for
/// them — so leaving them here would abort the rewrite before
/// `collect_desugar_edits` could spell them out as forms.
pub(crate) fn collect_lexical_edits(
    source: SourceText<'_>,
    target: Lexicon,
    desugared: &[Token<'static>],
) -> Result<Vec<Edit>, String> {
    let mut edits = Vec::new();
    // Where the atom before this token ends, when the token touches it.
    let mut atom_end = None;

    for token in source.tokens()? {
        let touches_atom = atom_end == Some(token.byte_offset);
        let end = token.byte_offset + token.len;
        atom_end = is_atom(&token.token).then_some(end);
        if source.in_shebang(&token) || desugared.contains(&token.token) {
            continue;
        }
        let lexeme = &source.text[token.byte_offset..end];
        let replacement = source
            .lexicon
            .respell(&token.token, lexeme, &target)
            .map_err(|e| format!("{}: {}", token.loc.position(), e))?;
        if let Some(mut replacement) = replacement {
            // `a;b` respelled in place is `a...b`, which reads as one symbol.
            if touches_atom && token.token == Token::Splice {
                replacement.insert(0, ' ');
            }
            edits.push(Edit::replace(token.byte_offset, end, replacement));
        }
    }

    Ok(edits)
}

/// Whether `token` is an atom whose text a splice written against it would
/// extend.
fn is_atom(token: &Token<'_>) -> bool {
    matches!(
        token,
        Token::Symbol(_)
            | Token::Keyword(_)
            | Token::Integer(_)
            | Token::Float(_)
            | Token::Bool(_)
            | Token::Nil
    )
}
