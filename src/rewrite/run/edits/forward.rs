// audited: 2026-12-30
//! The epoch 18 rule over a file as written: a note at each forward read the compiler refuses.
//!
//! docs/epochs/bodies.md

use crate::epoch::transform::{forward_reads, Unit};
use crate::epoch::{extract_epoch, CURRENT_EPOCH};
use crate::reader::read_syntax_all_in;
use crate::rewrite::text::SourceText;
use crate::syntax::SyntaxHeap;

/// A note `LINE:COL: why` at each forward read in `src`, a file written at
/// `epoch`. The rule reads forms every other rule has migrated, so this
/// migrates the tree as the compiler does, and each place is one in the text
/// as written.
pub(crate) fn forward_notes(
    src: SourceText<'_>,
    epoch: u64,
    unit: Unit,
) -> Result<Vec<String>, String> {
    let mut home = SyntaxHeap::new();
    let arena = home.arena();
    read_syntax_all_in(arena, src.text, src.name, src.lexicon)
        .and_then(|mut forms| {
            extract_epoch(&mut forms)?;
            forward_reads(&arena, &mut forms, epoch, CURRENT_EPOCH, unit)
        })
        .map(|reads| {
            reads
                .iter()
                .map(|read| format!("{}:{}: {}", read.span.line, read.span.col, read.message))
                .collect()
        })
        .map_err(|e| e.to_string())
}
