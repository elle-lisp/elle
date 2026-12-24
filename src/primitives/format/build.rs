// audited: 2026-12-24
//! Template reconstruction: splice formatted values into literal segments, unescaping `{{`/`}}` as we go.
//!
//! src/primitives/format/overview.md

use super::parse::Placeholder;
use crate::primitives::string::seam::Apart;
use crate::segment::Generation;

/// Build the output string by replacing placeholders with formatted values.
///
/// Handles `{{` → `{` and `}}` → `}` escape sequences in the literal
/// segments between placeholders. A value and the text beside it keep their
/// graphemes apart, as `string` keeps them.
pub(super) fn build_output(
    template: &str,
    placeholders: &[Placeholder<'_>],
    formatted: &[String],
    gen: Generation,
) -> String {
    let mut result = Apart::new(gen);
    let mut last_end = 0;

    for (i, ph) in placeholders.iter().enumerate() {
        // Append literal segment, unescaping `{{` and `}}`
        result.push(&unescape(&template[last_end..ph.start]));
        result.push(&formatted[i]);
        last_end = ph.end;
    }

    // Append trailing literal segment
    result.push(&unescape(&template[last_end..]));
    result.into_text()
}

/// `segment` with `{` for each `{{` and `}` for each `}}`.
fn unescape(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    let bytes = segment.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' && i + 1 < bytes.len() && bytes[i + 1] == b'{' {
            out.push('{');
            i += 2;
        } else if bytes[i] == b'}' && i + 1 < bytes.len() && bytes[i + 1] == b'}' {
            out.push('}');
            i += 2;
        } else {
            // SAFETY: the original string is valid UTF-8, and we only split
            // on ASCII bytes (`{`, `}`), so each remaining byte is part of a
            // valid UTF-8 sequence.  Push the full char.
            let ch = segment[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}
