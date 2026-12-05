// audited: 2026-12-05
//! `string/grapheme-at` and `string/grapheme-end`: one grapheme read by byte offset, from a string or an @string.
//!
//! docs/strings.md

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
    if let Some(text) = value.as_str() {
        return read(ctx, text);
    }
    if let Some(bytes) = value.string_mut_read() {
        return match std::str::from_utf8(&bytes) {
            Ok(text) => read(ctx, text),
            Err(e) => {
                let message = format!("{}: @string contains invalid UTF-8: {}", name, e);
                (SIG_ERROR, ctx.error("encoding-error", message))
            }
        };
    }
    let message = format!(
        "{}: expected string or @string, got {}",
        name,
        value.type_name()
    );
    (SIG_ERROR, ctx.error("type-error", message))
}

/// Run `read` over the text of arg 0, a string or an @string, and the byte
/// offset arg 1 names, or answer the error `name` emits for either argument.
fn read_at(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    name: &str,
    read: impl FnOnce(&mut NativeCtx<'_>, &str, usize) -> (SignalBits, Value),
) -> (SignalBits, Value) {
    let offset = match args[1].as_int() {
        Some(n) if n >= 0 => n as usize,
        Some(n) => {
            let message = format!("{}: offset must not be negative, got {}", name, n);
            return (SIG_ERROR, ctx.error("argument-error", message));
        }
        None => {
            let message = format!(
                "{}: expected an integer offset, got {}",
                name,
                args[1].type_name()
            );
            return (SIG_ERROR, ctx.error("type-error", message));
        }
    };
    with_text(ctx, &args[0], name, |ctx, text| read(ctx, text, offset))
}

/// The grapheme that holds a byte offset, or nil at or past the end.
pub(crate) fn prim_grapheme_at(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    read_at(
        ctx,
        args,
        "string/grapheme-at",
        |ctx, text, offset| match crate::segment::grapheme_span(
            text,
            offset,
            ctx.unicode_generation(),
        ) {
            Some((start, end)) => (SIG_OK, ctx.string(&text[start..end])),
            None => (SIG_OK, Value::NIL),
        },
    )
}

/// The byte offset where the grapheme that holds a byte offset ends, or the
/// size at or past the end.
pub(crate) fn prim_grapheme_end(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    read_at(ctx, args, "string/grapheme-end", |ctx, text, offset| {
        let end = crate::segment::grapheme_span(text, offset, ctx.unicode_generation())
            .map_or(text.len(), |(_, end)| end);
        (SIG_OK, Value::int(end as i64))
    })
}

primitive! {
    "string/grapheme-at" => prim_grapheme_at {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "The grapheme that holds the byte at an offset of a string or @string, or nil at or past the end. It segments that grapheme alone.",
        params: &["s", "offset"],
        category: "string",
        example: "(string/grapheme-at \"a\u{1F44B}\u{1F3FD}b\" 3) #=> \"\u{1F44B}\u{1F3FD}\"",
        effect: RegionEffect::Fresh,
    }
    "string/grapheme-end" => prim_grapheme_end {
        ret: RetType::Int,
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "The byte offset where the grapheme that holds an offset of a string or @string ends, or the size at or past the end.",
        params: &["s", "offset"],
        category: "string",
        example: "(string/grapheme-end \"a\u{1F44B}\u{1F3FD}b\" 3) #=> 9",
        effect: RegionEffect::Immediate,
    }
}
