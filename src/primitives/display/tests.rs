// audited: 2026-12-01
//! `pp` cuts a string preview and fills a line by graphemes, so multibyte text neither panics nor wraps early.
//!
//! docs/strings.md

use super::render;
use crate::segment::Generation;
use crate::value::{build, Value};
use crate::vm::VM;

// The counter-factual measured in bytes: a cut at byte 60 inside a character
// panicked, and a line of 67 graphemes in 127 bytes broke across two lines.

/// What `pp` prints for the list of `items`, or for the one string when
/// `items` holds one and `bare` is set.
fn shown(items: &[&str], bare: bool) -> String {
    let vm = VM::new();
    // SAFETY: the heap outlives this call, and nothing else borrows it.
    let heap = unsafe { &mut *vm.heap_ptr };
    let region = heap.new_runtime_region();
    let strings: Vec<Value> = items
        .iter()
        .map(|s| build::string(heap, s, region))
        .collect();
    let val = if bare {
        strings[0]
    } else {
        build::list(heap, strings, region)
    };
    render(val, None, Generation::NEWEST)
}

#[test]
fn a_two_byte_character_across_byte_60_is_kept_whole() {
    let s = format!("a{}", "é".repeat(40));
    assert_eq!(shown(&[&s], true), format!("\"{s}\""), "41 graphemes fit");
    assert_eq!(shown(&[&s], false), format!("(\"{s}\")"), "nested too");
    let long = format!("a{}", "é".repeat(80));
    assert_eq!(
        shown(&[&long], true),
        format!("\"a{}...\"", "é".repeat(59)),
        "past 60 graphemes the preview shows the first 60"
    );
}

#[test]
fn a_four_byte_character_across_byte_60_is_kept_whole() {
    for prefix in ["a", "ab", "abc"] {
        let s = format!("{prefix}{}", "😀".repeat(70));
        assert_eq!(
            shown(&[&s], true),
            format!("\"{prefix}{}...\"", "😀".repeat(60 - prefix.len())),
            "the cut after {prefix:?} stops between characters"
        );
    }
}

#[test]
fn a_line_of_80_graphemes_holds_more_than_80_bytes() {
    let s = "é".repeat(30);
    assert_eq!(
        shown(&[&s, &s], false),
        format!("(\"{s}\" \"{s}\")"),
        "67 graphemes stay on one line"
    );
}
