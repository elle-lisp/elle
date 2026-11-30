// audited: 2026-11-30
//! The epoch 18 rule over source text: a note at each forward read the compiler refuses.
//!
//! docs/epochs/bodies.md

use super::defs::Note;
use super::*;
use crate::epoch::forward;
use crate::reader::read_syntax_all;
use crate::syntax::SyntaxHeap;

/// A note at each forward read in `text`, the file `name`, which every other
/// rule has rewritten. The rule changes no form, so the notes are all it makes.
pub(crate) fn forward_notes(text: &str, name: &str) -> Result<Vec<Note>, String> {
    let mut home = SyntaxHeap::new();
    let forms = read_syntax_all(home.arena(), text, name)?;
    // The reader's spans start after a shebang line, and a note indexes the
    // text whole.
    let shebang = shebang_len(text);
    Ok(forward::refusals(&forms)
        .into_iter()
        .map(|refusal| Note {
            at: refusal.span.start as usize + shebang,
            text: refusal.message,
        })
        .collect())
}
