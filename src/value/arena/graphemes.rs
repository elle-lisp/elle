// audited: 2026-12-24
//! The grapheme reads of a string or an `@string`: its count, where one starts, the bytes of one, and which starts at a byte.
//!
//! docs/impl/graphemes.md

use std::ops::Range;

use super::*;
use crate::segment::map::GraphemeMap;
use crate::segment::{self, Generation};
use crate::value::store::GraphemeCache;

/// A grapheme boundary of a text: the byte where grapheme `index` starts, or
/// the end of the text, whose index is the count.
#[derive(Clone, Copy)]
struct Boundary {
    index: usize,
    byte: usize,
}

/// The boundary a read looks for: the first at or past an index or a byte.
#[derive(Clone, Copy)]
enum Target {
    Index(usize),
    Byte(usize),
}

impl Target {
    /// The answer in plain text of `len` bytes, where an index is a byte.
    fn in_plain(self, len: usize) -> Boundary {
        let (Target::Index(at) | Target::Byte(at)) = self;
        let at = at.min(len);
        Boundary {
            index: at,
            byte: at,
        }
    }

    /// The answer in the text `map` describes, or `None` for a byte inside a
    /// grapheme, an index past the last grapheme, or the end.
    fn in_map(self, map: &GraphemeMap<'_>) -> Option<Boundary> {
        match self {
            Target::Index(index) => map.start(index).map(|byte| Boundary { index, byte }),
            Target::Byte(byte) => map.rank(byte).map(|index| Boundary { index, byte }),
        }
    }

    /// The answer a segmentation of `text` finds, or `None` once it has read
    /// `allowance` bytes without one.
    fn in_text(self, text: &str, gen: Generation, allowance: usize) -> Option<Boundary> {
        let mut at = Boundary { index: 0, byte: 0 };
        let mut graphemes = segment::graphemes(text, gen);
        loop {
            let found = match self {
                Target::Index(index) => at.index >= index,
                Target::Byte(byte) => at.byte >= byte,
            };
            if found {
                return Some(at);
            }
            if at.byte >= allowance {
                return None;
            }
            match graphemes.next() {
                Some(g) => {
                    at.index += 1;
                    at.byte += g.len();
                }
                None => return Some(at),
            }
        }
    }
}

/// Find `target` in `text`, the text of `value`, by what its shell knows, by a
/// segmentation its allowance covers, or by the map built once that is spent.
fn find(
    heap: &mut FiberHeap,
    value: Value,
    text: &str,
    gen: Generation,
    target: Target,
) -> Option<Boundary> {
    let len = text.len();
    let Some(cache) = value.grapheme_cache() else {
        return target.in_text(text, gen, usize::MAX);
    };
    if cache.is_plain(len) {
        return Some(target.in_plain(len));
    }
    if cache.map(len).is_none() {
        if let Some(found) = target.in_text(text, gen, cache.allowance(len)) {
            if found.byte == len {
                cache.learn(found.index, len);
            } else {
                cache.spend(found.byte);
            }
            return Some(found);
        }
        build_map(heap, value, text, gen, cache);
    }
    match cache.map(len) {
        Some(map) => target.in_map(&map).or_else(|| {
            let index = cache.count(len)?;
            matches!(target, Target::Index(i) if i >= index)
                .then_some(Boundary { index, byte: len })
        }),
        // No region of this heap holds the shell, so there is no map.
        None => target.in_text(text, gen, usize::MAX),
    }
}

/// Build the map of `text` in the region of `heap` that holds the shell of
/// `value`, or nothing when none does.
fn build_map(
    heap: &mut FiberHeap,
    value: Value,
    text: &str,
    gen: Generation,
    cache: &GraphemeCache,
) {
    if let Some(region) = heap.owning_region_of(value) {
        cache.build(text, gen, |words| {
            heap.alloc_room_in_region::<u64>(words, region)
        });
    }
}

/// The number of graphemes in `text`, or `None` for a value that is no text.
pub fn grapheme_count(text: Value, gen: Generation) -> Option<usize> {
    text.with_text(|s| {
        let Some(cache) = text.grapheme_cache() else {
            return segment::grapheme_count(s, gen);
        };
        cache.count(s.len()).unwrap_or_else(|| {
            let count = segment::grapheme_count(s, gen);
            cache.learn(count, s.len());
            count
        })
    })
}

/// The number of graphemes in `text` when its shell holds it, at no cost per
/// byte.
pub fn known_grapheme_count(text: Value) -> Option<usize> {
    text.with_text(|s| text.grapheme_cache()?.count(s.len()))
        .flatten()
}

/// The byte where grapheme `index` of `text` starts. The index one past the
/// last grapheme answers the byte length, and any later one `None`, as does a
/// value that is no text.
pub fn grapheme_start(
    heap: &mut FiberHeap,
    text: Value,
    index: usize,
    gen: Generation,
) -> Option<usize> {
    text.with_text(|s| {
        let found = find(heap, text, s, gen, Target::Index(index))?;
        (found.index == index).then_some(found.byte)
    })
    .flatten()
}

/// The bytes of grapheme `index` of `text`, or `None` past the last one.
pub fn grapheme_bytes(
    heap: &mut FiberHeap,
    text: Value,
    index: usize,
    gen: Generation,
) -> Option<Range<usize>> {
    let start = grapheme_start(heap, text, index, gen)?;
    // A text cut between graphemes keeps every grapheme after the cut.
    text.with_text(|s| segment::graphemes(&s[start..], gen).next().map(str::len))
        .flatten()
        .map(|len| start..start + len)
}

/// The index of the grapheme of `text` that starts at `byte`, or `None` when
/// none starts there.
pub fn grapheme_rank(
    heap: &mut FiberHeap,
    text: Value,
    byte: usize,
    gen: Generation,
) -> Option<usize> {
    text.with_text(|s| {
        let found = find(heap, text, s, gen, Target::Byte(byte))?;
        (found.byte == byte && byte < s.len()).then_some(found.index)
    })
    .flatten()
}
