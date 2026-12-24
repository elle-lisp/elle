// audited: 2026-12-24
//! A string that crosses between two Unicode generations: the receiver counts by its own, whatever the sender had read.
//!
//! docs/impl/graphemes.md
//! docs/impl/send/detach.md

use super::*;
use crate::segment::Generation::{self, G16, G17};
use crate::value::arena::{grapheme_bytes, grapheme_count, grapheme_start};

/// Count `v`, and read it at every index twice, so it has all a read can leave.
fn read_all(heap: &mut FiberHeap, v: Value, gen: Generation) -> usize {
    let n = grapheme_count(v, gen).expect("text");
    for i in (0..n).chain(0..n) {
        assert!(grapheme_bytes(heap, v, i, gen).is_some());
    }
    n
}

// U+10EFA joins the letter before it under Unicode 17 alone. The
// counter-factual is a detach that moves the shell as it lies: the receiver
// then answers the sender's count, and finds graphemes where the sender did.
#[test]
fn a_detached_string_is_counted_by_the_receivers_generation() {
    for mutable in [false, true] {
        let mut src = traited_heap();
        let region = src.new_runtime_region();
        let text = "a\u{10EFA}".repeat(300);
        let root = if mutable {
            build::string_mut(&mut src, text, region)
        } else {
            build::string(&mut src, text, region)
        };
        assert_eq!(read_all(&mut src, root, G17), 300);
        let parcel = Parcel::detach_owned(&mut src, &SymbolTable::new(), root)
            .expect("the detach refused a string");
        drop(src);

        let mut dst = traited_heap();
        let got = attach(parcel, &mut dst, &mut SymbolTable::new());
        assert_eq!(read_all(&mut dst, got.root, G16), 600, "mutable: {mutable}");
        assert_eq!(
            grapheme_start(&mut dst, got.root, 1, G16),
            Some(1),
            "the mark starts a grapheme of its own under Unicode 16"
        );
        dst.decref_region_if_present(region_of(&got));
    }
}

#[test]
fn a_sealed_copy_is_counted_by_the_receivers_generation() {
    let mut src = traited_heap();
    let region = src.new_runtime_region();
    let root = build::string(&mut src, "a\u{10EFA}".repeat(300), region);
    assert_eq!(read_all(&mut src, root, G17), 300);
    let parcel = parcel_of(&mut src, &SymbolTable::new(), root);
    let mut dst = traited_heap();
    let got = attach(parcel, &mut dst, &mut SymbolTable::new());
    assert_eq!(read_all(&mut dst, got.root, G16), 600);
    dst.decref_region_if_present(region_of(&got));
}
