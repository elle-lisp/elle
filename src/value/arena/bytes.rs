// audited: 2026-12-24
//! The byte-store funnels: the one write an `@bytes` takes, the one an `@string` takes, and an append built on each.
//!
//! docs/impl/mutable.md
//! docs/strings.md
//! docs/impl/graphemes.md

use super::*;

/// Replace the bytes in `range` of an `@bytes` with `with`, and answer the
/// bytes it removed. A byte store holds no `Value`, so no region tracking
/// runs. A store that must grow claims its new extent in the region of `heap`
/// whose pages hold the shell.
///
/// Panics if `store` is not an `@bytes`, if `range` is out of bounds, or if
/// the store must grow and no region of `heap` holds it: a shell another
/// thread's heap owns, which a cross-thread channel delivers.
pub fn bytes_splice(
    heap: &mut FiberHeap,
    store: Value,
    range: std::ops::Range<usize>,
    with: &[u8],
) -> Vec<u8> {
    let bytes = store.bytes_store().expect("bytes_splice: expected @bytes");
    let room = growth_room(heap, store, "bytes_splice");
    bytes.splice(range, with, room, <[u8]>::to_vec)
}

/// Append `with` to an `@bytes`: a [`bytes_splice`] at the end.
pub fn bytes_append(heap: &mut FiberHeap, store: Value, with: &[u8]) {
    let end = store
        .bytes_mut_read()
        .expect("bytes_append: expected @bytes")
        .len();
    bytes_splice(heap, store, end..end, with);
}

/// Replace the bytes in `range` of an `@string` with the text `with`, and
/// answer the text it removed. An `@string` holds valid UTF-8, and this is
/// the one write that changes it: `with` is text, and each end of `range`
/// falls between code points, so the result is valid UTF-8 too. Keeping whole
/// graphemes is the caller's rule (docs/strings.md). The grapheme cache keeps
/// only what the new text still proves.
///
/// Panics if `store` is not an `@string`, if an end of `range` falls inside a
/// code point or out of bounds, or on the growth failure [`bytes_splice`]
/// names.
pub fn string_splice(
    heap: &mut FiberHeap,
    store: Value,
    range: std::ops::Range<usize>,
    with: &str,
) -> String {
    let bytes = store
        .string_store()
        .expect("string_splice: expected @string");
    let cache = store
        .grapheme_cache()
        .expect("string_splice: expected @string");
    let was_plain = store
        .with_text(|text| {
            assert!(
                text.is_char_boundary(range.start) && text.is_char_boundary(range.end),
                "string_splice: {range:?} splits a code point of {} bytes",
                text.len()
            );
            cache.is_plain(text.len())
        })
        .expect("string_splice: expected @string");
    let room = growth_room(heap, store, "string_splice");
    let new = range.start..range.start + with.len();
    let removed = bytes.splice(range, with.as_bytes(), room, |removed| {
        String::from_utf8(removed.to_vec()).expect("string_splice: removed whole code points")
    });
    cache.wrote(was_plain, &bytes.read(), new);
    removed
}

/// Append the text `with` to an `@string`: a [`string_splice`] at the end.
pub fn string_append(heap: &mut FiberHeap, store: Value, with: &str) {
    let end = store
        .string_mut_read()
        .expect("string_append: expected @string")
        .len();
    string_splice(heap, store, end..end, with);
}
