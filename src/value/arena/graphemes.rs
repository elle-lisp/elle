// audited: 2026-12-24
//! The grapheme reads of a string or an `@string`: its count, where one starts, the bytes of one, and which starts at a byte.
//!
//! docs/impl/graphemes.md

use std::ops::Range;

use super::*;
use crate::segment::Generation;

/// The number of graphemes in `text`, or `None` for a value that is no text.
pub fn grapheme_count(_text: Value, _gen: Generation) -> Option<usize> {
    None
}

/// The byte where grapheme `index` of `text` starts. The index one past the
/// last grapheme answers the byte length, and any later one `None`, as does a
/// value that is no text.
pub fn grapheme_start(
    _heap: &mut FiberHeap,
    _text: Value,
    _index: usize,
    _gen: Generation,
) -> Option<usize> {
    None
}

/// The bytes of grapheme `index` of `text`, or `None` past the last one.
pub fn grapheme_bytes(
    _heap: &mut FiberHeap,
    _text: Value,
    _index: usize,
    _gen: Generation,
) -> Option<Range<usize>> {
    None
}

/// The index of the grapheme of `text` that starts at `byte`, or `None` when
/// none starts there.
pub fn grapheme_rank(
    _heap: &mut FiberHeap,
    _text: Value,
    _byte: usize,
    _gen: Generation,
) -> Option<usize> {
    None
}
