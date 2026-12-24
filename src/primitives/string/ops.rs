// audited: 2026-12-24
//! The string operations: split, replace, trim, join, and the contains, starts-with and ends-with tests.
//!
//! docs/strings.md
//!
//! Each argument read as text is a string or an @string, through `as_text`.

use super::*;

/// Split string or @string on delimiter, returning an array
pub(crate) fn prim_string_split(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let s = text!(ctx, &args[0], "string-split");
    let delimiter = text!(ctx, &args[1], "string-split");
    if delimiter.is_empty() {
        return (
            SIG_ERROR,
            ctx.error(
                "argument-error",
                "string-split: delimiter cannot be empty".to_string(),
            ),
        );
    }
    let parts: Vec<Value> = s.split(&delimiter).map(|s| ctx.string(s)).collect();
    (SIG_OK, ctx.array(parts))
}

/// Replace all occurrences of old with new in a string or buffer
pub(crate) fn prim_string_replace(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let s = text!(ctx, &args[0], "string-replace");
    let old = text!(ctx, &args[1], "string-replace");
    if old.is_empty() {
        return (
            SIG_ERROR,
            ctx.error(
                "argument-error",
                "string-replace: search string cannot be empty".to_string(),
            ),
        );
    }
    let new = text!(ctx, &args[2], "string-replace");
    let replaced = s.replace(&*old, &new);
    (SIG_OK, like_subject(ctx, &args[0], replaced))
}

/// Trim leading and trailing whitespace from a string or buffer
pub(crate) fn prim_string_trim(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let s = text!(ctx, &args[0], "string-trim");
    let trimmed = s.trim().to_string();
    (SIG_OK, like_subject(ctx, &args[0], trimmed))
}

/// Check if string or buffer contains substring
pub(crate) fn prim_string_contains(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let haystack = text!(ctx, &args[0], "string-contains?");
    let needle = text!(ctx, &args[1], "string-contains?");
    (SIG_OK, Value::bool(haystack.contains(&*needle)))
}

/// Check if string or buffer starts with prefix
pub(crate) fn prim_string_starts_with(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let s = text!(ctx, &args[0], "string-starts-with?");
    let prefix = text!(ctx, &args[1], "string-starts-with?");
    (SIG_OK, Value::bool(s.starts_with(&*prefix)))
}

/// Check if string or buffer ends with suffix
pub(crate) fn prim_string_ends_with(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let s = text!(ctx, &args[0], "string-ends-with?");
    let suffix = text!(ctx, &args[1], "string-ends-with?");
    (SIG_OK, Value::bool(s.ends_with(&*suffix)))
}

/// Join sequence of strings with separator
pub(crate) fn prim_string_join(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let seq = &args[0];
    let separator = text!(ctx, &args[1], "string-join");

    let vec = if let Some(elems) = seq.array_to_vec() {
        elems
    } else {
        // Fall back to list unwrapping for lists and syntax
        match seq.list_to_vec_in(ctx.heap_mut()) {
            Ok(v) => v,
            Err(_) => {
                return type_error!(ctx, seq, "string-join", "sequence (list, tuple, or array)")
            }
        }
    };

    let mut joined = seam::Apart::new(ctx.unicode_generation());
    for (i, val) in vec.iter().enumerate() {
        if i > 0 {
            joined.push(&separator);
        }
        joined.push(&text!(ctx, val, "string-join"));
    }
    (SIG_OK, ctx.string(joined.into_text()))
}
