// audited: 2026-12-24
//! The grapheme reads: what they answer, when they claim a map, and what a write forgets.
//!
//! docs/impl/graphemes.md

use super::*;
use crate::segment::{graphemes, Generation};
use crate::value::build;

/// U+10EFA joins the letter before it under Unicode 17 alone.
const DIVERGES: &str = "a\u{10EFA}";

/// Hold each read of `v` to a segmentation of its text, every third index from
/// the start and then from the end.
fn assert_reads(heap: &mut FiberHeap, v: Value, gen: Generation, what: &str) {
    let text = v.with_text(str::to_string).expect("text");
    let mut starts = vec![0];
    for g in graphemes(&text, gen) {
        starts.push(starts[starts.len() - 1] + g.len());
    }
    let n = starts.len() - 1;
    let forward = (0..n + 1).step_by(3);
    for i in forward.clone().chain(forward.rev()) {
        let start = Some(starts[i]);
        assert_eq!(grapheme_start(heap, v, i, gen), start, "{what}: start {i}");
        let bytes = (i < n).then(|| starts[i]..starts[i + 1]);
        assert_eq!(grapheme_bytes(heap, v, i, gen), bytes, "{what}: bytes {i}");
        let rank = (i < n).then_some(i);
        assert_eq!(
            grapheme_rank(heap, v, starts[i], gen),
            rank,
            "{what}: rank {i}"
        );
    }
    assert_eq!(grapheme_count(v, gen), Some(n), "{what}: count");
    assert_eq!(grapheme_start(heap, v, n + 1, gen), None, "{what}: past");
}

#[test]
fn each_read_agrees_with_a_segmentation_under_each_generation() {
    for &gen in Generation::ALL {
        for piece in ["a", "é", "\r\n", "🇺🇸", "ab—é\r\nनमस्ते", DIVERGES] {
            for times in [0, 1, 3, 20, 400] {
                let heap = &mut FiberHeap::new();
                let region = heap.new_runtime_region();
                let text = piece.repeat(times);
                let what = format!("{piece:?} {times} times under {gen:?}");
                let fixed = build::string(heap, &text, region);
                assert_reads(heap, fixed, gen, &what);
                let mutable = build::string_mut(heap, text, region);
                assert_reads(heap, mutable, gen, &what);
            }
        }
    }
}

#[test]
fn a_value_that_is_no_text_has_no_graphemes() {
    let heap = &mut FiberHeap::new();
    let (array, _) = array_in_fresh_region(heap);
    for v in [Value::int(3), Value::NIL, array] {
        assert_eq!(grapheme_count(v, Generation::NEWEST), None);
        assert_eq!(grapheme_start(heap, v, 0, Generation::NEWEST), None);
    }
}

/// The pages `heap` claims while `read` runs.
fn claimed(heap: &mut FiberHeap, read: impl FnOnce(&mut FiberHeap)) -> usize {
    let before = heap.page_claims();
    read(heap);
    (heap.page_claims() - before) as usize
}

/// Read `v` at each index in order, `times` times over.
fn sweep(heap: &mut FiberHeap, v: Value, times: usize) {
    let n = grapheme_count(v, Generation::NEWEST).expect("text");
    for i in (0..times).flat_map(|_| 0..n) {
        grapheme_bytes(heap, v, i, Generation::NEWEST);
    }
}

// The first read of each view in a walk by `rest` lands near its start. A map
// built there costs the whole tail at every step of the walk.
#[test]
fn a_read_near_the_start_of_a_long_text_claims_nothing() {
    let heap = &mut FiberHeap::new();
    let region = heap.new_runtime_region();
    let v = build::string(heap, "é".repeat(1 << 20), region);
    let pages = claimed(heap, |heap| {
        for i in 0..100 {
            assert_eq!(
                grapheme_start(heap, v, i, Generation::NEWEST),
                Some(2 * i),
                "grapheme {i}"
            );
        }
    });
    assert_eq!(pages, 0, "a hundred reads near the start claimed pages");
}

#[test]
fn plain_text_claims_no_map() {
    let heap = &mut FiberHeap::new();
    let region = heap.new_runtime_region();
    let v = build::string(heap, "a".repeat(1 << 16), region);
    let pages = claimed(heap, |heap| sweep(heap, v, 1));
    assert_eq!(
        grapheme_start(heap, v, 1 << 16, Generation::NEWEST),
        Some(1 << 16)
    );
    assert_eq!(pages, 0, "a sweep over plain text claimed pages");
}

// A thread's heap can be handed a shell another heap owns, and it must not
// write a map into pages it does not hold.
#[test]
fn a_heap_that_does_not_hold_the_shell_reads_it_and_claims_nothing() {
    let home = &mut FiberHeap::new();
    let region = home.new_runtime_region();
    let v = build::string(home, "é".repeat(4000), region);
    let far = &mut FiberHeap::new();
    let (at_home, away) = (home.page_claims(), far.page_claims());
    assert_reads(far, v, Generation::NEWEST, "from another heap");
    assert_eq!((home.page_claims(), far.page_claims()), (at_home, away));
}

#[test]
fn a_write_forgets_what_it_can_change_and_no_reader_sees_the_old_text() {
    let gen = Generation::NEWEST;
    for piece in ["a", "é", "ab\r\n"] {
        let heap = &mut FiberHeap::new();
        let region = heap.new_runtime_region();
        let v = build::string_mut(heap, piece.repeat(300), region);
        let writes = [
            (0..0, "é"),
            (3..3, "x"),
            (0..2, ""),
            (1..1, "\r"),
            (2..2, "\n"),
        ];
        for (range, with) in writes {
            sweep(heap, v, 1);
            // A range that splits a code point of this text is no write.
            let whole =
                v.with_text(|t| t.is_char_boundary(range.start) && t.is_char_boundary(range.end));
            if whole == Some(true) {
                string_splice(heap, v, range.clone(), with);
            }
            let what = format!("{piece:?} after {with:?} at {range:?}");
            assert_reads(heap, v, gen, &what);
        }
    }
}
