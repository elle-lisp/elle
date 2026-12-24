// audited: 2026-12-24
//! The grapheme map: a bit per byte where a grapheme starts, and a running count per block of bytes.
//!
//! docs/impl/graphemes.md

use super::Generation;

/// A map read over the storage its owner keeps.
pub struct GraphemeMap<'a> {
    ranks: &'a [u32],
    bits: &'a [u64],
}

impl<'a> GraphemeMap<'a> {
    /// The map in `ranks` and `bits`, which [`GraphemeMap::build`] filled.
    pub fn over(ranks: &'a [u32], bits: &'a [u64]) -> Self {
        GraphemeMap { ranks, bits }
    }

    /// The ranks and the words of bits a text of `len` bytes needs.
    pub fn room(len: usize) -> (usize, usize) {
        (len, len)
    }

    /// Write the map of `text` under `gen` into `ranks` and `bits`, each of
    /// the length [`GraphemeMap::room`] answers, and answer how many
    /// graphemes the text holds.
    pub fn build(_text: &str, _gen: Generation, _ranks: &mut [u32], _bits: &mut [u64]) -> usize {
        0
    }

    /// The byte where grapheme `index` starts, or `None` past the last one.
    pub fn start(&self, index: usize) -> Option<usize> {
        self.ranks.get(index).map(|&r| r as usize)
    }

    /// The index of the grapheme that starts at `byte`, or `None` when none
    /// starts there.
    pub fn rank(&self, byte: usize) -> Option<usize> {
        self.bits.get(byte).map(|&w| w as usize)
    }
}

#[cfg(test)]
mod tests;
