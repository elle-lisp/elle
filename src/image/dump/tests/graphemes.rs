// audited: 2026-12-24
//! A dump of a string holds the same bytes whatever a program read of it, and the image reads as the string did.
//!
//! docs/impl/graphemes.md
//! docs/impl/image/dumping.md

use super::*;
use crate::segment::Generation;
use crate::value::arena::{grapheme_bytes, grapheme_count, grapheme_start};
use crate::value::build;

const TEXTS: [&str; 3] = ["plain text", "é", "ab\r\n"];

/// Dump `root` to a file of its own and answer the file's bytes.
fn dumped(heap: &mut FiberHeap, root: Value, tag: &str) -> Vec<u8> {
    let file = ImageFile::new(tag);
    super::super::dump(heap, &SymbolTable::new(), root, &file.path).expect("dump");
    std::fs::read(&file.path).expect("the image file")
}

// The counter-factual: a dump that copies the count and the map's address
// writes a different file once a program has read the string.
#[test]
fn a_dump_does_not_show_what_was_read() {
    for text in TEXTS {
        let mut heap = FiberHeap::new();
        let region = heap.new_runtime_region();
        let root = build::string(&mut heap, text.repeat(300), region);
        let before = dumped(&mut heap, root, "unread");
        let n = grapheme_count(root, Generation::NEWEST).expect("text");
        for i in (0..n).chain(0..n) {
            assert!(grapheme_bytes(&mut heap, root, i, Generation::NEWEST).is_some());
        }
        let after = dumped(&mut heap, root, "read");
        assert!(before == after, "reading {text:?} changed its image");
    }
}

#[test]
fn a_hydrated_string_reads_at_every_index() {
    for text in TEXTS {
        let (mut heap, got) = round_trip(
            |heap, arena| build::string(heap, text.repeat(300), arena.region()),
            "indexed",
        );
        let gen = Generation::NEWEST;
        let n = grapheme_count(got.root, gen).expect("text");
        let mut at = 0;
        for i in 0..n {
            let bytes = grapheme_bytes(&mut heap, got.root, i, gen).expect("a grapheme");
            assert_eq!(bytes.start, at, "grapheme {i} of {text:?}");
            at = bytes.end;
        }
        assert_eq!(at, text.len() * 300);
        assert_eq!(grapheme_start(&mut heap, got.root, n, gen), Some(at));
    }
}
