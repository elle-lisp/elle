// audited: 2026-12-24
//! The seq `slice`: a view over an immutable string or bytes, and a copy of every other sequence.
//!
//! docs/bytes.md
//! docs/strings.md
//! docs/impl/graphemes.md

use super::*;
use crate::primitives::access::resolve_slice_index;
use crate::value::arena::{grapheme_count, grapheme_start};

/// The byte range of graphemes `start..end` of `text`, a string or an @string,
/// and how many it holds. Each index resolves over the grapheme count as
/// `resolve_slice_index` resolves it. `None` for a value that is no text.
fn grapheme_range(
    text: Value,
    start: i64,
    end: i64,
    ctx: &NativeCtx,
) -> Option<(std::ops::Range<usize>, usize)> {
    let gen = ctx.unicode_generation();
    let count = grapheme_count(text, gen)?;
    let s = resolve_slice_index(start, count);
    let e = resolve_slice_index(end, count);
    if s >= e {
        return Some((0..0, 0));
    }
    let from = grapheme_start(ctx.heap_mut(), text, s, gen)?;
    let to = grapheme_start(ctx.heap_mut(), text, e, gen)?;
    Some((from..to, e - s))
}

/// Slice a sequence from start to end (type-preserving).
///
/// An immutable string or bytes answers a view over its own payload, and the
/// region walk keeps the source alive under it (docs/impl/values.md). A
/// mutable one copies, because a write can shift or move its store under a
/// view.
pub fn seq_slice(val: &Value, start: i64, end: i64, ctx: &mut NativeCtx) -> Result<Value, Value> {
    if let Some(b) = val.as_bytes() {
        let s = resolve_slice_index(start, b.len());
        let e = resolve_slice_index(end, b.len());
        return Ok(ctx.bytes_view(if s >= e { &[] } else { &b[s..e] }));
    }
    if let Some((bytes, count)) = grapheme_range(*val, start, end, ctx) {
        if let Some(text) = val.as_str() {
            return Ok(ctx.string_cut(&text[bytes], Some(count)));
        }
        if let Some(part) = val.with_text(|text| text[bytes].to_string()) {
            return Ok(ctx.string_mut(part));
        }
    }
    if let Some(r) = with_raw_bytes(val, |b, m| {
        let s = resolve_slice_index(start, b.len());
        let e = resolve_slice_index(end, b.len());
        if s >= e {
            make_bytes(vec![], m, ctx)
        } else {
            make_bytes(b[s..e].to_vec(), m, ctx)
        }
    }) {
        return Ok(r);
    }
    if let Some(r) = with_array(val, |elems, m| {
        let s = resolve_slice_index(start, elems.len());
        let e = resolve_slice_index(end, elems.len());
        if s >= e {
            make_array(vec![], m, ctx)
        } else {
            make_array(elems[s..e].to_vec(), m, ctx)
        }
    }) {
        return Ok(r);
    }
    // Lists
    if val.is_empty_list() || val.is_pair() {
        let elems = val
            .list_to_vec()
            .map_err(|e| ctx.error("type-error", e.to_string()))?;
        let s = resolve_slice_index(start, elems.len());
        let e = resolve_slice_index(end, elems.len());
        if s >= e {
            return Ok(Value::EMPTY_LIST);
        }
        let mut result = Value::EMPTY_LIST;
        for v in elems[s..e].iter().rev() {
            result = ctx.pair(*v, result);
        }
        return Ok(result);
    }
    Err(seq_type_error("slice", val, ctx))
}

#[cfg(test)]
mod tests;
