// audited: 2026-12-24
//! The grapheme map: a bit per byte where a grapheme starts, and a running count per block of bytes.
//!
//! docs/impl/graphemes.md

use super::{graphemes, Generation};

/// The bytes of text one word of bits describes.
const WORD: usize = u64::BITS as usize;
/// The words of bits one rank stands before.
const BLOCK_WORDS: usize = 8;
const BLOCK: usize = BLOCK_WORDS * WORD;

/// A map read over the storage its owner keeps.
pub struct GraphemeMap<'a> {
    /// For each block, how many graphemes start before it.
    ranks: &'a [u32],
    /// For each byte, whether a grapheme starts there, the lowest bit first.
    bits: &'a [u64],
}

impl<'a> GraphemeMap<'a> {
    /// The map in `ranks` and `bits`, which [`GraphemeMap::build`] filled.
    pub fn over(ranks: &'a [u32], bits: &'a [u64]) -> Self {
        GraphemeMap { ranks, bits }
    }

    /// The ranks and the words of bits a text of `len` bytes needs.
    pub fn room(len: usize) -> (usize, usize) {
        (len.div_ceil(BLOCK), len.div_ceil(WORD))
    }

    /// Write the map of `text` under `gen` into `ranks` and `bits`, each of
    /// the length [`GraphemeMap::room`] answers, and answer how many
    /// graphemes the text holds.
    pub fn build(text: &str, gen: Generation, ranks: &mut [u32], bits: &mut [u64]) -> usize {
        bits.fill(0);
        let (mut at, mut count) = (0, 0);
        for g in graphemes(text, gen) {
            bits[at / WORD] |= 1 << (at % WORD);
            at += g.len();
            count += 1;
        }
        let mut before = 0;
        for (rank, block) in ranks.iter_mut().zip(bits.chunks(BLOCK_WORDS)) {
            *rank = before;
            before += block.iter().map(|word| word.count_ones()).sum::<u32>();
        }
        count
    }

    /// The byte where grapheme `index` starts, or `None` past the last one.
    pub fn start(&self, index: usize) -> Option<usize> {
        // Of blocks that share a rank, the last holds the grapheme: none starts
        // in the ones before it.
        let block = self
            .ranks
            .partition_point(|&rank| rank as usize <= index)
            .checked_sub(1)?;
        let mut left = index - self.ranks[block] as usize;
        let first = block * BLOCK_WORDS;
        for (at, &word) in self.bits.iter().enumerate().skip(first).take(BLOCK_WORDS) {
            let starts = word.count_ones() as usize;
            if left < starts {
                return Some(at * WORD + nth_bit(word, left));
            }
            left -= starts;
        }
        None
    }

    /// The index of the grapheme that starts at `byte`, or `None` when none
    /// starts there.
    pub fn rank(&self, byte: usize) -> Option<usize> {
        let at = byte / WORD;
        let (word, bit) = (*self.bits.get(at)?, 1 << (byte % WORD));
        if word & bit == 0 {
            return None;
        }
        let block = at / BLOCK_WORDS;
        let before: u32 = self.bits[block * BLOCK_WORDS..at]
            .iter()
            .map(|word| word.count_ones())
            .sum();
        Some((self.ranks[block] + before + (word & (bit - 1)).count_ones()) as usize)
    }
}

/// The place of set bit `n` of `word`, which holds more than `n`.
fn nth_bit(mut word: u64, n: usize) -> usize {
    for _ in 0..n {
        word &= word - 1;
    }
    word.trailing_zeros() as usize
}

#[cfg(test)]
mod tests;
