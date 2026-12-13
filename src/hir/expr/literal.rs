// audited: 2026-12-12
//! The two kinds a string literal takes: a quoted inline string when it fits, and a `String` the lowerer materializes.
//!
//! docs/impl/inline.md

use super::HirKind;
use crate::value::Value;

impl HirKind {
    /// The kind of a string literal: the `Quote` of an inline string when the
    /// text fits, which allocates nothing, and otherwise a `String`, which the
    /// lowerer materializes into the region the solver assigns it. Every string
    /// literal is built here, so a `String` always holds more than `INLINE_MAX`
    /// bytes, and no region is ever assigned to a literal that would leave it
    /// empty.
    pub fn string_literal(text: String) -> HirKind {
        match Value::inline_string(&text) {
            Some(inline) => HirKind::Quote(inline),
            None => HirKind::String(text),
        }
    }

    /// The text of a string literal, whichever form
    /// [`HirKind::string_literal`] gave it.
    pub fn literal_text(&self) -> Option<&str> {
        match self {
            HirKind::String(text) => Some(text),
            HirKind::Quote(v) => v.as_str(),
            _ => None,
        }
    }
}
