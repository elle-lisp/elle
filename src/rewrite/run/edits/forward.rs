// audited: 2026-12-01
//! The epoch 18 rule over source text: a note at each forward read the compiler refuses.
//!
//! docs/epochs/bodies.md

use super::*;
use crate::epoch::forward;
use crate::reader::read_syntax_all;
use crate::syntax::SyntaxHeap;

/// A note the rule makes: the byte it points at in the text, and what it says.
pub(crate) struct Note {
    pub at: usize,
    pub text: String,
}

/// A note at each forward read in `text`, the file `name`, which every other
/// rule has rewritten. The rule changes no form, so the notes are all it makes.
pub(crate) fn forward_notes(text: &str, name: &str) -> Result<Vec<Note>, String> {
    let mut home = SyntaxHeap::new();
    let forms = read_syntax_all(home.arena(), text, name).map_err(|e| e.to_string())?;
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

/// Each note as `LINE:COL: what it says`, with the line and column of its
/// byte in `text` counted from 1 as the reader counts them: a column in
/// characters.
pub(crate) fn note_lines(text: &str, notes: &[Note]) -> Vec<String> {
    notes
        .iter()
        .map(|note| {
            let before = &text[..note.at];
            let line = before.matches('\n').count() + 1;
            let col = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
            format!("{line}:{col}: {}", note.text)
        })
        .collect()
}
