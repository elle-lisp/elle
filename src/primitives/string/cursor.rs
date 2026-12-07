// audited: 2026-12-06
//! `%grapheme-at` and `%grapheme-end`: one grapheme read by byte offset, from a string or an @string.
//!
//! docs/strings.md
//! docs/intrinsics.md
//!
//! Each is total on every integer offset, so a call-position site that proves
//! its operands cannot raise. A bare op checks its operands here at run time,
//! so each declares `:error`.
//! The validating `string/grapheme-at` and `string/grapheme-end` are stdlib
//! wrappers over them.

use crate::primitives::ctx::NativeCtx;
use crate::primitives::def::{RegionEffect, RetType};
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_ERROR, SIG_OK};
use crate::value::types::Arity;
use crate::value::Value;

/// Run `read` over the text of `value`, a string or an @string, or answer the
/// error `name` emits for any other value. An @string stays read until `read`
/// returns, so `read` must not write to it.
pub(super) fn with_text(
    ctx: &mut NativeCtx<'_>,
    value: &Value,
    name: &str,
    read: impl FnOnce(&mut NativeCtx<'_>, &str) -> (SignalBits, Value),
) -> (SignalBits, Value) {
    match value.with_text(|text| read(&mut *ctx, text)) {
        Some(answer) => answer,
        None => {
            let message = format!(
                "{}: expected string or @string, got {}",
                name,
                value.type_name()
            );
            (SIG_ERROR, ctx.error("type-error", message))
        }
    }
}

/// Run `read` over the text of arg 0, a string or an @string, and the byte
/// offset arg 1 names, or answer the error `name` emits for either argument.
/// `read` sees `None` for a negative offset, which lies before the start.
fn read_at(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    name: &str,
    read: impl FnOnce(&mut NativeCtx<'_>, &str, Option<usize>) -> (SignalBits, Value),
) -> (SignalBits, Value) {
    let Some(offset) = args[1].as_int() else {
        let message = format!(
            "{}: expected an integer offset, got {}",
            name,
            args[1].type_name()
        );
        return (SIG_ERROR, ctx.error("type-error", message));
    };
    let offset = usize::try_from(offset).ok();
    with_text(ctx, &args[0], name, |ctx, text| read(ctx, text, offset))
}

/// The grapheme that holds a byte offset, or nil before the start, or at or
/// past the end.
pub(crate) fn prim_grapheme_at(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    read_at(ctx, args, "%grapheme-at", |ctx, text, offset| {
        let span = offset.and_then(|offset| {
            crate::segment::grapheme_span(text, offset, ctx.unicode_generation())
        });
        match span {
            Some((start, end)) => (SIG_OK, ctx.string(&text[start..end])),
            None => (SIG_OK, Value::NIL),
        }
    })
}

/// The byte offset where the grapheme that holds an offset ends: 0 before the
/// start, and the size at or past the end.
pub(crate) fn prim_grapheme_end(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    read_at(ctx, args, "%grapheme-end", |ctx, text, offset| {
        let end = match offset {
            None => 0,
            Some(offset) => crate::segment::grapheme_span(text, offset, ctx.unicode_generation())
                .map_or(text.len(), |(_, end)| end),
        };
        (SIG_OK, Value::int(end as i64))
    })
}

primitive! {
    "%grapheme-at" => prim_grapheme_at {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "The grapheme that holds the byte at an offset of a string or @string, or nil before the start, or at or past the end. It segments that grapheme alone.",
        params: &["s", "offset"],
        category: "intrinsic",
        example: "(%grapheme-at \"a\u{1F44B}\u{1F3FD}b\" 3) #=> \"\u{1F44B}\u{1F3FD}\"",
        effect: RegionEffect::Fresh,
    }
    "%grapheme-end" => prim_grapheme_end {
        signal: Signal::errors(),
        ret: RetType::Int,
        arity: Arity::Exact(2),
        doc: "The byte offset where the grapheme that holds an offset of a string or @string ends: 0 before the start, and the size at or past the end.",
        params: &["s", "offset"],
        category: "intrinsic",
        example: "(%grapheme-end \"a\u{1F44B}\u{1F3FD}b\" 3) #=> 9",
        effect: RegionEffect::Immediate,
    }
}
