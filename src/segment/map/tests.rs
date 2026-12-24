// audited: 2026-12-24
//! The map against a plain segmentation, at every index and every byte, under each generation.
//!
//! docs/impl/graphemes.md

use super::*;
use crate::segment::graphemes;

/// Texts whose graphemes start on, before and after the edges of a word and a
/// block. The last one segments differently under each generation.
fn texts() -> Vec<String> {
    let mut texts: Vec<String> = [0, 1, 63, 64, 65, 511, 512, 513, 1024, 1500]
        .into_iter()
        .map(|n| "a".repeat(n))
        .collect();
    texts.extend(
        [
            "é",
            "\r\n",
            "🇺🇸",
            "🇺🇸🇫",
            "👨\u{200D}👩\u{200D}👧\u{200D}👦",
            "ab—é\r\nनमस्ते",
        ]
        .map(|piece| piece.repeat(200)),
    );
    // One grapheme longer than a block, so a whole block starts none.
    texts.push(format!("xy{}z", "\u{301}".repeat(900)));
    texts.push("a\u{10EFA}".repeat(300));
    texts
}

#[test]
fn the_map_agrees_with_a_segmentation_at_every_index_and_byte() {
    for text in texts() {
        for &gen in Generation::ALL {
            let mut starts = Vec::new();
            let mut at = 0;
            for g in graphemes(&text, gen) {
                starts.push(at);
                at += g.len();
            }
            let (ranks, bits) = GraphemeMap::room(text.len());
            let (mut ranks, mut bits) = (vec![7; ranks], vec![7; bits]);
            let count = GraphemeMap::build(&text, gen, &mut ranks, &mut bits);
            let what = format!("{:?}.. under {gen:?}", text.chars().next());
            assert_eq!(count, starts.len(), "the count of {what}");

            let map = GraphemeMap::over(&ranks, &bits);
            for (i, &start) in starts.iter().enumerate() {
                assert_eq!(map.start(i), Some(start), "grapheme {i} of {what}");
            }
            assert_eq!(map.start(count), None, "past the end of {what}");
            for byte in 0..=text.len() {
                let want = starts.binary_search(&byte).ok();
                assert_eq!(map.rank(byte), want, "byte {byte} of {what}");
            }
        }
    }
}

#[test]
fn a_map_takes_about_an_eighth_of_its_text() {
    let len = 1 << 20;
    let (ranks, bits) = GraphemeMap::room(len);
    let bytes = ranks * 4 + bits * 8;
    assert!(
        bytes * 100 <= len * 14,
        "a map of {len} bytes takes {bytes}"
    );
}
