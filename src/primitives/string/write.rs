// audited: 2026-12-05
//! `put` on a string or @string, `insert`, `remove` and `popn` on an @string, and `string/joins?`: the writes that keep graphemes.
//!
//! docs/strings.md

use super::cursor::with_text;
use crate::primitives::access::resolve_index;
use crate::primitives::ctx::NativeCtx;
use crate::primitives::def::{RegionEffect, RetType};
use crate::segment::{self, Generation};
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_ERROR, SIG_OK};
use crate::value::types::Arity;
use crate::value::Value;
use std::ops::Range;

/// Whether `value`, written at byte `start` of `result`, is grapheme `index`
/// there and covers no other bytes, and `result` holds `count` graphemes.
fn stays_one(
    result: &str,
    start: usize,
    value: &str,
    index: usize,
    count: usize,
    gen: Generation,
) -> bool {
    let (mut at, mut seen, mut placed) = (0, 0, false);
    for g in segment::graphemes(result, gen) {
        if seen == index {
            placed = at == start && g.len() == value.len();
        }
        at += g.len();
        seen += 1;
    }
    placed && seen == count
}

/// The byte offset where grapheme `index` of `graphemes` starts.
fn grapheme_start(graphemes: &[&str], index: usize) -> usize {
    graphemes[..index].iter().map(|g| g.len()).sum()
}

/// The byte span of grapheme `index` of `text`, and the text with `value` in
/// its place, when `value` stays one grapheme there. Otherwise the message of
/// the argument-error `put` emits.
fn put_span(
    text: &str,
    index: i64,
    value: &str,
    gen: Generation,
) -> Result<(Range<usize>, String), String> {
    let graphemes: Vec<&str> = segment::graphemes(text, gen).collect();
    let Some(i) = resolve_index(index, graphemes.len()) else {
        return Err(format!(
            "put: index {} out of bounds (length {})",
            index,
            graphemes.len()
        ));
    };
    let start = grapheme_start(&graphemes, i);
    let span = start..start + graphemes[i].len();
    let result = [&text[..span.start], value, &text[span.end..]].concat();
    if stays_one(&result, start, value, i, graphemes.len(), gen) {
        Ok((span, result))
    } else {
        Err(format!(
            "put: {:?} does not stay one grapheme at index {}",
            value, index
        ))
    }
}

/// The byte offset where `insert` writes `value` into `text` at grapheme
/// `index`, when `value` stays one grapheme there. An index past the length
/// appends, as an `@array`'s does. Otherwise the message of the error.
fn insert_at(text: &str, index: i64, value: &str, gen: Generation) -> Result<usize, String> {
    let graphemes: Vec<&str> = segment::graphemes(text, gen).collect();
    let len = graphemes.len();
    let i = match resolve_index(index, len) {
        Some(i) => i,
        None if index >= 0 => len,
        None => {
            return Err(format!(
                "insert: index {} out of bounds (length {})",
                index, len
            ))
        }
    };
    let start = grapheme_start(&graphemes, i);
    let result = [&text[..start], value, &text[start..]].concat();
    if stays_one(&result, start, value, i, len + 1, gen) {
        Ok(start)
    } else {
        Err(format!(
            "insert: {:?} does not stay one grapheme at index {}",
            value, index
        ))
    }
}

/// `put` on a string or an @string, or `None` for any other container.
pub(crate) fn put_string(ctx: &mut NativeCtx<'_>, args: &[Value]) -> Option<(SignalBits, Value)> {
    let mutable = args[0].is_string_mut();
    if !mutable && !args[0].is_string() {
        return None;
    }
    let kind = if mutable { "@string" } else { "string" };
    let Some(index) = args[1].as_int() else {
        let message = format!(
            "put: {} index must be integer, got {}",
            kind,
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
    let mut splice = None;
    let answer = with_text(ctx, &args[0], "put", |ctx, text| {
        match put_span(text, index, &value, gen) {
            Err(message) => (SIG_ERROR, ctx.error("argument-error", message)),
            Ok((span, _)) if mutable => {
                splice = Some(span);
                (SIG_OK, args[0])
            }
            Ok((_, result)) => (SIG_OK, ctx.string(result)),
        }
    });
    // The splice refuses to run under a live read, so it waits for with_text.
    if let Some(span) = splice {
        crate::value::arena::string_splice(ctx.heap_mut(), args[0], span, &value);
    }
    Some(answer)
}

/// `insert` on an @string: one grapheme at a grapheme index, under `put`'s
/// rule. Arg 1 is the index, already read as an integer.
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
    let gen = ctx.unicode_generation();
    let mut at = None;
    let answer = with_text(ctx, &args[0], "insert", |ctx, text| {
        match insert_at(text, index, &value, gen) {
            Ok(start) => {
                at = Some(start);
                (SIG_OK, args[0])
            }
            Err(message) => (SIG_ERROR, ctx.error("argument-error", message)),
        }
    });
    // The splice refuses to run under a live read, so it waits for with_text.
    if let Some(start) = at {
        crate::value::arena::string_splice(ctx.heap_mut(), args[0], start..start, &value);
    }
    answer
}

/// The byte span of `count` graphemes of an @string from grapheme `from`,
/// stopping at the end.
fn grapheme_span_of(value: &Value, from: usize, count: usize, gen: Generation) -> Range<usize> {
    value
        .with_text(|text| {
            let graphemes: Vec<&str> = segment::graphemes(text, gen).collect();
            let to = from.saturating_add(count).min(graphemes.len());
            grapheme_start(&graphemes, from)..grapheme_start(&graphemes, to)
        })
        .expect("an @string")
}

/// The number of graphemes of an @string.
fn grapheme_count(value: &Value, gen: Generation) -> usize {
    value
        .with_text(|text| segment::grapheme_count(text, gen))
        .expect("an @string")
}

/// `remove` on an @string: `count` graphemes from grapheme `index`, or none
/// when the index is out of bounds, as an `@array`'s remove does.
pub(crate) fn remove_string(ctx: &mut NativeCtx<'_>, string: Value, index: i64, count: usize) {
    let gen = ctx.unicode_generation();
    if let Some(from) = resolve_index(index, grapheme_count(&string, gen)) {
        let span = grapheme_span_of(&string, from, count, gen);
        crate::value::arena::string_splice(ctx.heap_mut(), string, span, "");
    }
}

/// `popn` on an @string: its last `count` graphemes, removed and answered as
/// a new @string.
pub(crate) fn popn_string(ctx: &mut NativeCtx<'_>, string: Value, count: usize) -> Value {
    let gen = ctx.unicode_generation();
    let len = grapheme_count(&string, gen);
    let span = grapheme_span_of(&string, len - count.min(len), count, gen);
    let removed = crate::value::arena::string_splice(ctx.heap_mut(), string, span, "");
    ctx.string_mut(removed)
}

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

/// Whether the first grapheme of arg 1 joins the last grapheme of arg 0.
pub(crate) fn prim_string_joins(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    with_text(ctx, &args[1], "string/joins?", |ctx, value| {
        let first = value.chars().next();
        with_text(ctx, &args[0], "string/joins?", |ctx, text| {
            let gen = ctx.unicode_generation();
            let joined = first.is_some_and(|c| joins(text, c, gen));
            (SIG_OK, Value::bool(joined))
        })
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
}
