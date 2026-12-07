// audited: 2026-12-07
//! How a tag encodes a value's type: the compares emitted code makes, the tag each heap object stamps, and a value's two words.
//!
//! docs/impl/values.md

#![cfg_attr(not(test), allow(dead_code))]

use super::Value;
use crate::value::heap::HeapTag;

/// One compare: a tag passes when `tag & mask == bits`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TagMatch {
    pub mask: u64,
    pub bits: u64,
}

/// A type test that emitted code makes. A tag passes when any of its pairs
/// matches it.
#[derive(Clone, Copy, Debug)]
pub struct TagTest(&'static [TagMatch]);

impl TagTest {
    /// A string or an @string.
    pub const STRING: TagTest = TagTest(&[]);
    /// A bytes value or an @bytes value.
    pub const BYTES: TagTest = TagTest(&[]);
    /// An immutable array.
    pub const ARRAY: TagTest = TagTest(&[]);
    /// An @array.
    pub const ARRAY_MUT: TagTest = TagTest(&[]);
    /// An immutable struct.
    pub const STRUCT: TagTest = TagTest(&[]);
    /// An @struct.
    pub const STRUCT_MUT: TagTest = TagTest(&[]);
    /// An immutable set.
    pub const SET: TagTest = TagTest(&[]);
    /// An @set.
    pub const SET_MUT: TagTest = TagTest(&[]);

    /// The pairs an emitter compiles, any one of which passes a tag.
    pub fn pairs(self) -> &'static [TagMatch] {
        self.0
    }

    /// Whether `tag` passes this test.
    pub fn matches(self, tag: u64) -> bool {
        let _ = tag;
        false
    }
}

/// The tag a value stamps when it points at a heap object of type `tag`.
pub(crate) fn heap_value_tag(tag: HeapTag) -> u64 {
    let _ = tag;
    0
}

impl Value {
    /// The tag and the payload, for a value that crosses a boundary unread:
    /// into compiled code, linear memory or an image.
    pub fn to_bits(self) -> (u64, u64) {
        (0, 0)
    }

    /// The value whose two words [`Value::to_bits`] answered. Bits from any
    /// other source make a heap value that points nowhere.
    pub fn from_bits(tag: u64, payload: u64) -> Value {
        let _ = (tag, payload);
        Value::NIL
    }
}

#[cfg(test)]
mod tests;
