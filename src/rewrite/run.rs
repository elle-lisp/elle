// audited: 2026-12-30
//! CLI entry point for `elle rewrite`.
//!
//! docs/epochs.md

use super::edit::{apply_edits, Edit};
use super::text::SourceText;
use crate::epoch::rules::{Lexicon, CURRENT_EPOCH};
use crate::epoch::transform::Unit;
use crate::epoch::{check_declared_lexicon, detect_epoch_in_source, fold, forward};
use crate::reader::{shebang_len, Token};

/// Run the rewrite tool. Returns exit code.
/// Exit codes: 0 = success (or no changes in --check mode), 1 = changes needed (--check), a form
/// left for its author, or error.
pub fn run(args: &[String]) -> i32 {
    let mut check = false;
    let mut dry_run = false;
    let mut list_rules = false;
    let mut from = None;
    let mut files = Vec::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--check" => check = true,
            "--dry-run" => dry_run = true,
            "--list-rules" => list_rules = true,
            "--from" => {
                i += 1;
                match args.get(i).map(|n| n.parse::<u64>()) {
                    Some(Ok(epoch)) if epoch <= CURRENT_EPOCH => from = Some(epoch),
                    _ => {
                        eprintln!("--from takes an epoch from 0 to {CURRENT_EPOCH}");
                        return 1;
                    }
                }
            }
            "--help" | "-h" => return help::write_out(help::print_help),
            other => {
                if !other.starts_with('-') {
                    files.push(other.to_string());
                } else {
                    eprintln!("Unknown option: {}", other);
                    return 1;
                }
            }
        }
        i += 1;
    }

    if list_rules {
        return help::write_out(help::list_rules);
    }

    if files.is_empty() {
        eprintln!("Error: no files specified");
        help::write_out(help::print_help);
        return 1;
    }

    let mut any_changes = false;
    // A file that failed, or that waits for its author.
    let mut had_errors = false;

    for file_path in &files {
        let source = match std::fs::read_to_string(file_path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("Error reading {}: {}", file_path, e);
                had_errors = true;
                continue;
            }
        };

        let rewritten = match rewrite_file_from(&source, file_path, from) {
            Ok(rewritten) => rewritten,
            Err(e) => {
                eprintln!("Error rewriting {}: {}", file_path, e);
                had_errors = true;
                continue;
            }
        };
        for note in &rewritten.notes {
            eprintln!("{}:{}", file_path, note);
        }
        if !rewritten.notes.is_empty() {
            eprintln!(
                "{}: left as written; fix each form named above, then run elle rewrite again",
                file_path
            );
            had_errors = true;
        }
        let Some((result, edit_count)) = rewritten.change else {
            continue;
        };
        any_changes = true;
        if check {
            println!("{}: {} edit(s) needed", file_path, edit_count);
        } else if dry_run {
            println!("{}: {} edit(s) would be applied", file_path, edit_count);
        } else {
            if let Err(e) = std::fs::write(file_path, &result) {
                eprintln!("Error writing {}: {}", file_path, e);
                had_errors = true;
                continue;
            }
            println!("{}: {} edit(s) applied", file_path, edit_count);
        }
    }

    if had_errors {
        return 1;
    }

    if check && any_changes {
        return 1;
    }

    0
}

/// Rewrite a single file's source. Returns `Ok(None)` when the file stays as
/// it stands, because it needs no change or because a form in it waits for its
/// author, and `Ok(Some((new_source, edit_count)))` if changes were made.
///
/// `file_path` is used only for error messages.
pub(crate) fn rewrite_file(
    source: &str,
    file_path: &str,
) -> Result<Option<(String, usize)>, String> {
    Ok(rewrite_file_with_notes(source, file_path)?.change)
}

/// What rewriting one file answers.
pub(crate) struct Rewritten {
    /// The new source and the edit count, or `None` when nothing changes. A
    /// file with a note never changes (docs/epochs.md).
    pub change: Option<(String, usize)>,
    /// A note `LINE:COL: why` for each form a rule leaves for its author,
    /// positioned in the source as written.
    pub notes: Vec<String>,
}

impl Rewritten {
    /// A file that stays as written, with a note for each form its author has
    /// to fix, or none when no rule reaches it.
    fn kept(notes: Vec<String>) -> Self {
        Rewritten {
            change: None,
            notes,
        }
    }

    /// A file whose every form a rule carries.
    fn changed(source: String, count: usize) -> Self {
        Rewritten {
            change: Some((source, count)),
            notes: Vec::new(),
        }
    }
}

/// [`rewrite_file`], and the notes of every rule.
pub(crate) fn rewrite_file_with_notes(source: &str, file_path: &str) -> Result<Rewritten, String> {
    rewrite_file_from(source, file_path, None)
}

/// [`rewrite_file_with_notes`], where a file that declares no epoch reads as
/// `fallback` and keeps declaring none. With no fallback it reads as the
/// current epoch and gains a tag.
///
/// The epoch 16 fold reads a tree, so it runs last, over the text the table
/// rules have rewritten. The fold cannot tell a module from a program, so it
/// folds any file whose last form is a `fn` form (docs/epochs.md). A `.md` file
/// is a program, so it never folds. The epoch 18 rule reads the file as
/// written, and one note from it keeps the whole file as it stands.
pub(crate) fn rewrite_file_from(
    source: &str,
    file_path: &str,
    fallback: Option<u64>,
) -> Result<Rewritten, String> {
    // A document's prose is masked byte for byte, so an edit to the code
    // lands at the same offset in the document.
    let code = crate::reader::sexp_text(source, file_path);
    let literate = file_path.ends_with(".md");
    let epoch_info = detect_epoch_in_source(&code, fallback).map_err(|e| e.to_string())?;
    // The rules that read this file. A declaration the prescan cannot see
    // did not choose the lexer that tokenized the file, so when the two
    // disagree about the rules there is nothing safe to rewrite.
    if let Some(info) = &epoch_info {
        check_declared_lexicon(info.epoch, source, file_path).map_err(|e| e.to_string())?;
    }
    let from = epoch_info.as_ref().map(|info| info.epoch).or(fallback);
    let tag_at = if literate {
        crate::reader::markdown_code_start(source).unwrap_or(0)
    } else {
        shebang_len(source)
    };
    let (mut edits, count) = rewrite_tables(&code, file_path, epoch_info, fallback, tag_at)?;
    if let Some(epoch) = from.filter(|epoch| forward::applies(*epoch, CURRENT_EPOCH)) {
        let written = SourceText::new(&code, file_path, Lexicon::for_epoch(epoch));
        let unit = if literate {
            Unit::Program
        } else {
            Unit::Module
        };
        let notes = forward_notes(written, epoch, unit)?;
        if !notes.is_empty() {
            return Ok(Rewritten::kept(notes));
        }
    }
    if edits.is_empty() {
        return Ok(Rewritten::kept(Vec::new()));
    }
    let text = apply_edits(source, &mut edits)?;
    if !literate && from.is_some_and(|epoch| fold::applies(epoch, CURRENT_EPOCH)) {
        let (folded, folds) = fold_module(&text, file_path)?;
        return Ok(Rewritten::changed(folded, count + folds));
    }
    Ok(Rewritten::changed(text, count))
}

pub(crate) mod edits;
mod lexical;
use edits::*;
pub(crate) use lexical::collect_lexical_edits;
mod help;
mod tables;
use tables::rewrite_tables;

#[cfg(test)]
mod tests;
