// audited: 2026-11-30
//! The epoch 17 rule over source text: the defs that assign, then each run of defs that moves becomes a let, keeping the layout.
//!
//! docs/epochs/bodies.md
//!
//! The edits touch a def's head, its closing paren, and the end of the let's
//! last form, and never a value or a form in the body. So a run nested in
//! another's value or body makes edits of its own that cannot overlap.

use super::assigns::assign_defs;
use super::*;
use crate::epoch::placement::{self, node_at, Def, Kind, Placement};
use crate::reader::read_syntax_all;
use crate::syntax::{Syntax, SyntaxHeap};

/// A note a rule makes: the byte it points at in the text the rule produced,
/// and what it says.
pub(crate) struct Note {
    pub at: usize,
    pub text: String,
}

/// `text`, which every other rule has rewritten, with each def the rule
/// assigns written as an assign, then read again, and each run of defs the
/// rule moves placed in a let. Answers the new text, the number of defs that
/// assign or move, and a note for each def the rule leaves.
pub(crate) fn place_defs(text: &str, name: &str) -> Result<(String, usize, Vec<Note>), String> {
    let (text, assigned) = assign_defs(text, name)?;
    let text = text.as_str();
    let mut home = SyntaxHeap::new();
    let forms = read_syntax_all(home.arena(), text, name)?;
    let plan = placement::plan(&forms);
    // The reader's spans start after a shebang line, and an edit indexes the
    // text whole.
    let shebang = shebang_len(text);
    let mut edits: Vec<Edit> = plan
        .placements
        .iter()
        .flat_map(|p| placement_edits(text, shebang, &forms, p))
        .collect();
    let placed = apply_edits(text, &mut edits)?;
    let notes = plan
        .notes
        .iter()
        .map(|note| Note {
            at: shifted(note.span.start as usize + shebang, &edits),
            text: format!("the epoch 17 rule leaves this def: {}", note.reason),
        })
        .collect();
    let moved: usize = plan.placements.iter().map(|p| p.count).sum();
    Ok((placed, assigned + moved, notes))
}

/// The edits one placement makes.
fn placement_edits(text: &str, shebang: usize, forms: &[Syntax], p: &Placement) -> Vec<Edit> {
    let parent = node_at(forms, &p.path);
    let items = parent.kind.children();
    // The let takes the begin's place only where nothing but space stands
    // between the begin's head and its first def. A comment there would go
    // with the head, so the begin stays around the let.
    let gap =
        &text[items[0].span.end as usize + shebang..items[p.first].span.start as usize + shebang];
    let whole = p.replaces && gap.trim().is_empty();
    binder_edits(
        text,
        shebang,
        &BindingForm {
            items,
            first: p.first,
            count: p.count,
            end: p.end,
            replaces: whole.then_some(parent.span.start),
        },
    )
}

/// Defs that one `let` binds over the forms after them.
struct BindingForm<'t> {
    /// The forms that hold the defs.
    items: &'t [Syntax],
    /// The index of the first def among them.
    first: usize,
    /// How many defs it binds.
    count: usize,
    /// The index past the last form the let takes in.
    end: usize,
    /// Where the `begin` the let takes the place of starts, if it takes one's
    /// place.
    replaces: Option<u32>,
}

/// The edits that make `b`'s defs one `let`.
fn binder_edits(text: &str, shebang: usize, b: &BindingForm<'_>) -> Vec<Edit> {
    let at = |offset: u32| offset as usize + shebang;
    let edit = Edit::replace;
    let blank = |from: u32, to: u32| text[at(from)..at(to)].trim().is_empty();
    let defs: Vec<Def<'_>> = b.items[b.first..b.first + b.count]
        .iter()
        .filter_map(Def::of)
        .collect();
    let body = &b.items[b.first + b.count..b.end];
    let whole = b.replaces.is_some();
    let mut edits = Vec::new();
    for (k, def) in defs.iter().enumerate() {
        let head = &def.items[0];
        let name = def.name();
        let start = match b.replaces {
            Some(begin) if k == 0 => begin,
            _ => def.node.span.start,
        };
        let open = if k == 0 { "(let [" } else { "" };
        edits.push(edit(at(start), at(head.span.end), open));
        if blank(head.span.end, name.span.start) {
            edits.push(edit(at(head.span.end), at(name.span.start), ""));
        }
        if def.needs_at() {
            edits.push(edit(at(name.span.start), at(name.span.start), "@"));
        }
        let last = k + 1 == defs.len();
        let close = match (last, body.is_empty()) {
            (false, _) => String::new(),
            (true, false) => "]".to_string(),
            (true, true) => format!("] {}{}", def.plain_name(), if whole { "" } else { ")" }),
        };
        let end = at(def.node.span.end);
        match def.kind {
            // The defn's own paren closes the function.
            Kind::Defn => {
                let params = at(def.items[2].span.start);
                edits.push(edit(params, params, "(fn "));
                if last {
                    edits.push(edit(end, end, &close));
                }
            }
            Kind::Def | Kind::Var => edits.push(edit(end - 1, end, &close)),
        }
    }
    match body.last() {
        Some(form) if !whole => {
            let end = at(form.span.end);
            edits.push(edit(end, end, ")"));
        }
        _ => {}
    }
    edits
}

/// Where the byte at `at` stands once `edits` apply.
pub(super) fn shifted(at: usize, edits: &[Edit]) -> usize {
    let before =
        |e: &&Edit| e.byte_offset + e.byte_len <= at && (e.byte_len > 0 || e.byte_offset < at);
    edits.iter().filter(before).fold(at as isize, |at, e| {
        at + e.replacement.len() as isize - e.byte_len as isize
    }) as usize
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
