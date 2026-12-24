// audited: 2026-12-24
//! The shells of a string and an `@string`: the constructors that fill the grapheme cache, and what a crossing clears of it.
//!
//! docs/impl/graphemes.md

use super::*;

impl HeapObject {
    /// An immutable string over `s`, which is UTF-8 and holds its final bytes.
    pub fn string(s: RegionSlice<u8>, traits: Value) -> Self {
        let graphemes = GraphemeCache::scanned(&s);
        HeapObject::LString {
            s,
            graphemes,
            traits,
        }
    }

    /// An `@string` over the text `data` holds.
    pub fn string_mut(data: ByteStore, traits: Value) -> Self {
        let graphemes = GraphemeCache::scanned(&data.read());
        HeapObject::LStringMut {
            data,
            graphemes,
            traits,
        }
    }

    /// Clear what a string's cache holds for this VM's Unicode generation
    /// alone, before the shell moves to another VM.
    pub(crate) fn forget_generation(&self) {
        match self {
            HeapObject::LString { s, graphemes, .. } => graphemes.forget_generation(s.len()),
            HeapObject::LStringMut {
                data, graphemes, ..
            } => graphemes.forget_generation(data.read().len()),
            _ => {}
        }
    }
}
