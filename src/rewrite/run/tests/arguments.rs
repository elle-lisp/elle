// audited: 2026-12-30
//! Tests for the epoch 23 rewrite of real source text: `sys/args` becomes the parameter `*arguments*`.
//!
//! docs/parameters.md
//! docs/epochs.md

use super::*;

#[test]
fn a_file_at_epoch_22_reads_the_parameter() {
    assert_eq!(
        rewritten_from(
            22,
            "; sys/args, first\n(def port (get (sys/args) 0))\n(run-with sys/args)\n"
        ),
        "; sys/args, first\n(def port (get (*arguments*) 0))\n(run-with *arguments*)\n",
        "the code moves, and the comment is the author's text"
    );
}
