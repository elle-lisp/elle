// audited: 2026-12-24
//! What two graphemes do where they meet: `string/joins?`, the builder that keeps pieces apart, and `string/reverse`.
//!
//! docs/strings.md

use super::cursor::with_text;
use super::like_subject;
use crate::primitives::ctx::NativeCtx;
use crate::primitives::def::{RegionEffect, RetType};
use crate::segment::{self, Generation};
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_OK};
use crate::value::types::Arity;
use crate::value::Value;

/// U+2060 WORD JOINER, which stands between two graphemes that would join.
/// UAX #29 classes it Control, and rules GB4 and GB5 break on both sides of a
/// Control whatever stands there, so it is always a grapheme alone. No Extend,
/// such as U+200C, does as much: none keeps a CR from an LF.
pub(crate) const JOINER: &str = "\u{2060}";

/// True when `first`, the first code point of a value, joins the last
/// grapheme of `text`. Each rule that joins reads the code point after the
/// boundary and code points before it inside one grapheme, so the last
/// grapheme alone is enough text to decide it.
fn joins(text: &str, first: char, gen: Generation) -> bool {
    let Some(last) = segment::graphemes(text, gen).next_back() else {
        return false;
    };
    let mut pair = String::with_capacity(last.len() + first.len_utf8());
    pair.push_str(last);
    pair.push(first);
    segment::grapheme_span(&pair, last.len(), gen).map(|(start, _)| start) != Some(last.len())
}

/// True when the first grapheme of `after` joins the last grapheme of `before`.
/// Of two ASCII characters, only a CR and an LF join.
pub(crate) fn meets(before: &str, after: &str, gen: Generation) -> bool {
    let (Some(last), Some(first)) = (before.as_bytes().last(), after.chars().next()) else {
        return false;
    };
    if last.is_ascii() && first.is_ascii() {
        return *last == b'\r' && first == '\n';
    }
    joins(before, first, gen)
}

/// Text built from pieces whose graphemes stay apart: a joiner goes between two
/// pieces that would join. Each seam is a boundary, so a piece meets only the
/// piece before it, and the text before that decides nothing.
pub(crate) struct Apart {
    text: String,
    /// The byte where the last piece that was not empty starts.
    piece: usize,
    gen: Generation,
}

impl Apart {
    pub(crate) fn new(gen: Generation) -> Self {
        Apart {
            text: String::new(),
            piece: 0,
            gen,
        }
    }

    /// Put `piece` after the text.
    pub(crate) fn push(&mut self, piece: &str) {
        if piece.is_empty() {
            return;
        }
        if meets(&self.text[self.piece..], piece, self.gen) {
            self.text.push_str(JOINER);
        }
        self.piece = self.text.len();
        self.text.push_str(piece);
    }

    pub(crate) fn into_text(self) -> String {
        self.text
    }
}

/// Tells, grapheme by grapheme, where a joiner is a separator: between two
/// graphemes that would join, whatever run of joiners stands there.
struct Seams<'a> {
    /// The last grapheme that was no joiner.
    before: Option<&'a str>,
    gen: Generation,
}

impl<'a> Seams<'a> {
    fn new(gen: Generation) -> Self {
        Seams { before: None, gen }
    }

    /// Whether `next` needs a separator from the grapheme before it.
    fn parts(&mut self, next: &'a str) -> bool {
        if next == JOINER {
            return false;
        }
        self.before
            .replace(next)
            .is_some_and(|before| meets(before, next, self.gen))
    }
}

/// The graphemes of `text` in the opposite order, each one whole. Between two
/// that would join, a run of joiners counts one as the separator. The first
/// pass drops it from the text, and the second adds it to the answer, so the
/// reversal of the answer is the text.
fn reversed(text: &str, gen: Generation) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut seams = Seams::new(gen);
    // Read forwards, because a step back through a run of flags counts every
    // indicator before it.
    for grapheme in segment::graphemes(text, gen) {
        if seams.parts(grapheme) {
            let separator = kept.pop();
            debug_assert_eq!(separator, Some(JOINER), "two joined graphemes were apart");
        }
        kept.push(grapheme);
    }
    let mut answer = String::with_capacity(text.len());
    let mut seams = Seams::new(gen);
    for grapheme in kept.into_iter().rev() {
        if seams.parts(grapheme) {
            answer.push_str(JOINER);
        }
        answer.push_str(grapheme);
    }
    answer
}

/// Whether the first grapheme of arg 1 joins the last grapheme of arg 0.
pub(crate) fn prim_string_joins(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    with_text(ctx, &args[1], "string/joins?", |ctx, value| {
        with_text(ctx, &args[0], "string/joins?", |ctx, text| {
            let joined = meets(text, value, ctx.unicode_generation());
            (SIG_OK, Value::bool(joined))
        })
    })
}

/// The reversal of a string or an @string, as a new value of the same type.
pub(crate) fn prim_string_reverse(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    with_text(ctx, &args[0], "string/reverse", |ctx, text| {
        let answer = reversed(text, ctx.unicode_generation());
        (SIG_OK, like_subject(ctx, &args[0], answer))
    })
}

primitive! {
    "string/joins?" => prim_string_joins {
        ret: RetType::Bool,
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "True when the first grapheme of value joins the last grapheme of s, so that appending value would change that grapheme. Each side is a string or @string.",
        params: &["s", "value"],
        category: "string",
        example: "(string/joins? \"\\r\" \"\\n\") #=> true",
        effect: RegionEffect::Immediate,
    }
    "string/reverse" => prim_string_reverse {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Return the graphemes of a string or @string in the opposite order, as a new value of the same type. U+2060 WORD JOINER parts two graphemes that would join, and reversing again drops it. `reverse` answers this for text.",
        params: &["s"],
        category: "string",
        example: "(string/reverse \"abc\") #=> \"cba\"",
        effect: RegionEffect::Fresh,
    }
}
