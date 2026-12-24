// audited: 2026-12-24
//! `put` on a string or @string, and `insert`, `remove` and `popn` on an @string: the writes that keep graphemes.
//!
//! docs/strings.md
//! docs/impl/graphemes.md

use super::seam::meets;
use crate::primitives::access::from_start;
use crate::primitives::ctx::NativeCtx;
use crate::segment::{self, Generation};
use crate::value::arena::{grapheme_bytes, grapheme_count, grapheme_start, string_splice};
use crate::value::fiber::{SignalBits, SIG_ERROR, SIG_OK};
use crate::value::Value;
use std::ops::Range;

/// Whether `value`, written over the bytes `span` of `text`, stays one
/// grapheme and changes no other. Each end of `span` falls between graphemes,
/// so the text on either side keeps its graphemes unless `value` joins one
/// across a seam.
fn stays_one(text: Value, span: &Range<usize>, value: &str, gen: Generation) -> bool {
    segment::grapheme_span(value, 0, gen) == Some((0, value.len()))
        && text
            .with_text(|text| {
                !meets(&text[..span.start], value, gen) && !meets(value, &text[span.end..], gen)
            })
            .expect("a string or an @string")
}

/// The number of graphemes in a string or an @string.
fn count_of(text: Value, gen: Generation) -> usize {
    grapheme_count(text, gen).expect("a string or an @string")
}

/// The argument-error of a write whose `index` lies outside `text`.
fn outside(
    ctx: &NativeCtx<'_>,
    name: &str,
    index: i64,
    text: Value,
    gen: Generation,
) -> (SignalBits, Value) {
    let len = count_of(text, gen);
    let message = format!("{name}: index {index} out of bounds (length {len})");
    (SIG_ERROR, ctx.error("argument-error", message))
}

/// The argument-error of a write whose `value` would not stay one grapheme.
fn joined(ctx: &NativeCtx<'_>, name: &str, index: i64, value: &str) -> (SignalBits, Value) {
    let message = format!("{name}: {value:?} does not stay one grapheme at index {index}");
    (SIG_ERROR, ctx.error("argument-error", message))
}

/// `put` on a string or an @string, or `None` for any other container.
pub(crate) fn put_string(ctx: &mut NativeCtx<'_>, args: &[Value]) -> Option<(SignalBits, Value)> {
    let text = args[0];
    let mutable = text.is_string_mut();
    if !mutable && !text.is_string() {
        return None;
    }
    let Some(index) = args[1].as_int() else {
        let message = format!(
            "put: {} index must be integer, got {}",
            text.type_name(),
            args[1].type_name()
        );
        return Some((SIG_ERROR, ctx.error("type-error", message)));
    };
    // A copy, so the value may be the @string the put writes.
    let value = match super::as_text(&args[2], "put", ctx) {
        Ok(text) => text,
        Err(e) => return Some(e),
    };
    let gen = ctx.unicode_generation();
    let span = from_start(text, index, gen)
        .and_then(|index| grapheme_bytes(ctx.heap_mut(), text, index, gen));
    let Some(span) = span else {
        return Some(outside(ctx, "put", index, text, gen));
    };
    if !stays_one(text, &span, &value, gen) {
        return Some(joined(ctx, "put", index, &value));
    }
    if mutable {
        string_splice(ctx.heap_mut(), text, span, &value);
        return Some((SIG_OK, text));
    }
    text.as_str().map(|s| {
        let result = [&s[..span.start], &value, &s[span.end..]].concat();
        (SIG_OK, ctx.string(result))
    })
}

/// `insert` on an @string: one grapheme at a grapheme index, under `put`'s
/// rule. Arg 1 is the index, already read as an integer. An index past the
/// length appends, as an `@array`'s does.
pub(crate) fn insert_string(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    index: i64,
) -> (SignalBits, Value) {
    // A copy, so the value may be the @string the insert writes.
    let value = match super::as_text(&args[2], "insert", ctx) {
        Ok(text) => text,
        Err(e) => return e,
    };
    let (text, gen) = (args[0], ctx.unicode_generation());
    let Some(at) = from_start(text, index, gen) else {
        return outside(ctx, "insert", index, text, gen);
    };
    let start = start_or_end(ctx, text, at, gen);
    if !stays_one(text, &(start..start), &value, gen) {
        return joined(ctx, "insert", index, &value);
    }
    string_splice(ctx.heap_mut(), text, start..start, &value);
    (SIG_OK, text)
}

/// The byte where grapheme `index` of an @string starts, or its size past the
/// last one.
fn start_or_end(ctx: &NativeCtx<'_>, string: Value, index: usize, gen: Generation) -> usize {
    grapheme_start(ctx.heap_mut(), string, index, gen)
        .or_else(|| string.with_text(str::len))
        .expect("an @string")
}

/// Remove `count` graphemes of an @string from grapheme `from`, stopping at
/// the end, and answer their text.
fn cut(ctx: &NativeCtx<'_>, string: Value, from: usize, count: usize, gen: Generation) -> String {
    let start = start_or_end(ctx, string, from, gen);
    let end = start_or_end(ctx, string, from.saturating_add(count), gen);
    string_splice(ctx.heap_mut(), string, start..end, "")
}

/// `remove` on an @string: `count` graphemes from grapheme `index`, or none
/// when the index is out of bounds, as an `@array`'s remove does.
pub(crate) fn remove_string(ctx: &mut NativeCtx<'_>, string: Value, index: i64, count: usize) {
    let gen = ctx.unicode_generation();
    if let Some(from) = from_start(string, index, gen) {
        cut(ctx, string, from, count, gen);
    }
}

/// `popn` on an @string: its last `count` graphemes, removed and answered as
/// a new @string.
pub(crate) fn popn_string(ctx: &mut NativeCtx<'_>, string: Value, count: usize) -> Value {
    let gen = ctx.unicode_generation();
    let from = count_of(string, gen).saturating_sub(count);
    let removed = cut(ctx, string, from, count, gen);
    ctx.string_mut(removed)
}
