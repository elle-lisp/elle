// audited: 2026-11-30
//! Tests for finding a name on a line: a prefix the reader splits off a token
//! is no part of the name after it.
//!
//! src/lsp/overview.md
//! docs/syntax.md

use super::*;

#[test]
fn a_name_after_a_splice_is_found_on_its_own() {
    // `.` may sit inside a name, so a scan that reads the dots of `...xs` as
    // name bytes finds no `xs` there, and a rename leaves that use behind.
    assert_eq!(nearest_token_col("(g ...xs)", "xs", 3), Some(7));
    assert_eq!(nearest_token_col("`(g ,...xs)", "xs", 3), Some(9));
}

#[test]
fn a_name_inside_a_longer_symbol_is_not_found() {
    assert_eq!(nearest_token_col("(g a...xs)", "xs", 3), None);
}
