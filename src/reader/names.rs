// audited: 2026-11-30
//! Whether a name found in source text is a token of its own, for the tools
//! that search the text for a binding's name to rename or locate it.
//!
//! docs/impl/reader.md

use crate::epoch::rules::Lexicon;

/// Whether `b` can sit inside a name token. A `.` can, so the dots of a
/// splice are read apart by [`name_stands_alone`].
fn is_name_byte(b: u8) -> bool {
    !b.is_ascii_whitespace()
        && !matches!(
            b,
            b'(' | b')'
                | b'['
                | b']'
                | b'{'
                | b'}'
                | b'|'
                | b'#'
                | b'"'
                | b'\''
                | b'`'
                | b','
                | b';'
        )
}

/// Whether a token starts at `at` in `text`: nothing a name holds touches it.
fn starts_token(text: &[u8], at: usize) -> bool {
    at == 0 || !is_name_byte(text[at - 1])
}

/// Whether the `len` bytes of `text` at `at` are a name token of their own.
/// A name byte touches neither end, except the splice the current lexicon
/// spells, written as a token of its own just before the name.
pub(crate) fn name_stands_alone(text: &[u8], at: usize, len: usize) -> bool {
    let end = at + len;
    let ends = end >= text.len() || !is_name_byte(text[end]);
    let splice = Lexicon::current().splice.spelling().as_bytes();
    let spliced = at >= splice.len()
        && &text[at - splice.len()..at] == splice
        && starts_token(text, at - splice.len());
    ends && (starts_token(text, at) || spliced)
}
