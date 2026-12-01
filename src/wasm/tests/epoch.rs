// audited: 2026-12-01
//! A program that declares an older epoch, compiled beside the stdlib.
//!
//! docs/impl/wasm.md
//! docs/impl/lexicon.md
//!
//! The stdlib is written in the current epoch, where `;` starts a comment.
//! Under epoch 20 `#` starts a comment and `;` is a splice. The counter-factual:
//! the full-module path joined the two texts and read them under the program's
//! declaration, so the stdlib's comments read as splices and nothing compiled.

use super::*;

#[test]
fn wasm_full_reads_an_older_epoch_beside_the_stdlib() {
    assert_eq!(
        eval_with_stdlib("(elle/epoch 20)\n# an epoch-20 comment\n(+ ;[1 2])"),
        "3",
        "the program reads under its own epoch's lexicon, and the stdlib \
         under the current one"
    );
}
