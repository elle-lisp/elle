// audited: 2026-11-29
//! Tests for the epoch 20 rewrite of real source text: a binding pattern stays as written.
//!
//! docs/destructuring.md
//! docs/epochs.md

use super::*;

#[test]
fn a_file_at_epoch_19_keeps_a_pattern_whose_head_names_a_macro() {
    // Epoch 20 carries no rule, so only the tag moves. A rule that rewrote the
    // pattern as a macro call would bind other names than the author wrote.
    let body = "(let [(when w) (list 1 2)] [when w])\n((fn (unless u) u) 1 2)\n";
    assert_eq!(rewritten_from(19, body), body);
}
