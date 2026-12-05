// audited: 2026-12-05
//! `put` on a string or @string, and `string/joins?`: the writes that keep a string's grapheme sequence.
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
    let start: usize = graphemes[..i].iter().map(|g| g.len()).sum();
    let span = start..start + graphemes[i].len();
    let result = [&text[..span.start], value, &text[span.end..]].concat();
    // The value stays one grapheme at its index when the result keeps the
    // count, and grapheme i covers the value's bytes and no others.
    let (mut at, mut count, mut placed) = (0, 0, false);
    for g in segment::graphemes(&result, gen) {
        if count == i {
            placed = at == start && g.len() == value.len();
        }
        at += g.len();
        count += 1;
    }
    if placed && count == graphemes.len() {
        Ok((span, result))
    } else {
        Err(format!(
            "put: {:?} does not stay one grapheme at index {}",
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
    let Some(value) = args[2].with_string(|v| v.to_string()) else {
        let message = format!(
            "put: {} value must be string, got {}",
            kind,
            args[2].type_name()
        );
        return Some((SIG_ERROR, ctx.error("type-error", message)));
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
        crate::value::arena::bytes_splice(ctx.heap_mut(), args[0], span, value.as_bytes());
    }
    Some(answer)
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
