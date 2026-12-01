// audited: 2026-11-30
//! Tests for finding a name in a span of source: a prefix the reader splits
//! off a token is no part of the name after it.
//!
//! docs/analysis/agent-reasoning.md
//! docs/syntax.md

use super::*;

#[test]
fn a_name_after_a_splice_is_found_on_its_own() {
    // `.` may sit inside a name, so a scan that reads the dots of `...xs` as
    // name bytes finds no `xs` there, and `compile/rename` leaves that use
    // behind.
    assert_eq!(find_name_in_span("(g ...xs)", 3, 9, "xs"), Some((6, 2)));
    assert_eq!(find_name_in_span("`(g ,...xs)", 4, 11, "xs"), Some((8, 2)));
}

#[test]
fn a_name_inside_a_longer_symbol_is_not_found() {
    assert_eq!(find_name_in_span("(g a...xs)", 3, 10, "xs"), None);
}
