// audited: 2026-12-30
//! CLI entry point for `elle rewrite`.
//!
//! docs/epochs.md

use super::edit::{apply_edits, Edit};
use super::engine::collect_edits;
use super::rule::{RenameSymbol, RewriteRule};
use super::text::SourceText;
use crate::epoch::rules::{
    collapsed_renames, desugar_rules_in_range, flatten_clause_rules_in_range,
    flatten_rules_in_range, millis_rules_in_range, removals_in_range, replace_rules_in_range,
    unwrap_rules_in_range, Lexicon, CURRENT_EPOCH,
};
use crate::epoch::transform::Unit;
use crate::epoch::{check_declared_lexicon, detect_epoch_in_source, fold, forward, EpochInfo};
use crate::reader::{shebang_len, Token};
use std::collections::HashMap;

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

/// The edits of every rule but the epoch 16 fold and the epoch 18 rule, over
/// the source text, and the count of edits they make. The tag goes at
/// `tag_at`.
fn rewrite_tables(
    source: &str,
    file_path: &str,
    epoch_info: Option<EpochInfo>,
    fallback: Option<u64>,
    tag_at: usize,
) -> Result<(Vec<Edit>, usize), String> {
    let file_epoch = epoch_info.as_ref().map(|info| info.epoch).or(fallback);
    let text = SourceText::new(
        source,
        file_path,
        Lexicon::for_epoch(file_epoch.unwrap_or(CURRENT_EPOCH)),
    );

    // Check for removed symbols before doing any rewrites
    if let Some(epoch) = file_epoch {
        let removals = removals_in_range(epoch, CURRENT_EPOCH);
        if !removals.is_empty() {
            check_removals(text, &removals)?;
        }
    }

    // Collect unwrap edits: (symbol (fn [] body...)) → body...
    let unwrap_edits = if let Some(epoch) = file_epoch {
        let unwraps = unwrap_rules_in_range(epoch, CURRENT_EPOCH);
        if unwraps.is_empty() {
            Vec::new()
        } else {
            collect_unwrap_edits(text, &unwraps)?
        }
    } else {
        Vec::new()
    };

    // Collect flatten edits: [[p1 v1] [p2 v2]] → [p1 v1 p2 v2]
    let flatten_edits = if let Some(epoch) = file_epoch {
        let flattens = flatten_rules_in_range(epoch, CURRENT_EPOCH);
        if flattens.is_empty() {
            Vec::new()
        } else {
            collect_flatten_edits(text, &flattens)?
        }
    } else {
        Vec::new()
    };

    // Collect flatten-clause edits: (cond (test body) ...) → (cond test body ...)
    let flatten_clause_edits = if let Some(epoch) = file_epoch {
        let flatten_clauses = flatten_clause_rules_in_range(epoch, CURRENT_EPOCH);
        if flatten_clauses.is_empty() {
            Vec::new()
        } else {
            collect_flatten_clause_edits(text, &flatten_clauses)?
        }
    } else {
        Vec::new()
    };

    // Normalize paren-delimited binding vectors to brackets:
    // (let (name val) ...) → (let [name val] ...)
    let binding_forms = &["let", "letrec", "let*", "if-let", "when-let", "when-ok"];
    let bracket_edits = collect_bracket_edits(text, binding_forms)?;

    // Build rename rules for this file's epoch
    let rename_rule = file_epoch.and_then(|epoch| {
        let renames = collapsed_renames(epoch, CURRENT_EPOCH);
        if renames.is_empty() {
            return None;
        }
        let owned: HashMap<String, String> = renames
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Some(RenameSymbol::new("epoch-migration", owned))
    });

    // Collect rename edits (token-level)
    let rules: Vec<&dyn RewriteRule> = rename_rule.iter().map(|r| r as &dyn RewriteRule).collect();
    let mut edits = collect_edits(text, &rules)?;

    // Durations in milliseconds become `:timeout` in seconds. Token-level
    // like the renames, so the structural filter below governs both.
    let millis = file_epoch
        .map(|epoch| millis_rules_in_range(epoch, CURRENT_EPOCH))
        .unwrap_or_default();
    edits.extend(collect_millis_edits(text, &millis)?);

    // Spell out every reader shorthand whose spelling this file's epoch still
    // had. Runs before the respelling because the two divide the same tokens:
    // a shorthand a rule owns has no spelling left to respell to.
    let shorthands = file_epoch
        .map(|epoch| desugar_rules_in_range(epoch, CURRENT_EPOCH))
        .unwrap_or_default();
    let desugar_edits = collect_desugar_edits(text, &shorthands)?;

    // Respell tokens whose lexical rules moved between the file's epoch and
    // this one. Token-level like the renames above, so the structural filter
    // below governs both (docs/impl/lexicon.md).
    edits.extend(collect_lexical_edits(
        text,
        Lexicon::current(),
        &shorthands,
    )?);
    edits.extend(desugar_edits);

    // Merge the structural edits (unwrap + flatten + bracket), filtering out
    // the token edits that fall within their spans.
    let structural_edits: Vec<Edit> = unwrap_edits
        .into_iter()
        .chain(flatten_edits)
        .chain(flatten_clause_edits)
        .chain(bracket_edits)
        .collect();
    if !structural_edits.is_empty() {
        edits.retain(|edit| {
            !structural_edits.iter().any(|re| {
                edit.byte_offset >= re.byte_offset
                    && edit.byte_offset + edit.byte_len <= re.byte_offset + re.byte_len
            })
        });
        edits.extend(structural_edits);
    }

    // Replace edits (whole-form rewrites through a template) come last. Each
    // builds its arguments from source text with every other edit inside them
    // applied, so those edits leave the list in favor of the replacement.
    if let Some(epoch) = file_epoch {
        let replaces = replace_rules_in_range(epoch, CURRENT_EPOCH);
        if !replaces.is_empty() {
            let replace_edits = collect_replace_edits(text, &replaces, &edits)?;
            edits.retain(|edit| {
                !replace_edits.iter().any(|re| {
                    edit.byte_offset >= re.byte_offset
                        && edit.byte_offset + edit.byte_len <= re.byte_offset + re.byte_len
                })
            });
            edits.extend(replace_edits);
        }
    }

    // Update the epoch tag: an old tag becomes the current one, and a file
    // with none gains one, except a file read as `fallback`, which keeps none.
    let needs_epoch_update = match &epoch_info {
        Some(info) => info.epoch != CURRENT_EPOCH,
        None => fallback.is_none(),
    };

    // The new tag is one edit, though it removes the old tag and inserts.
    let count = edits.len() + usize::from(needs_epoch_update);
    if needs_epoch_update {
        // Remove old epoch tag if present.
        if let Some(info) = &epoch_info {
            let mut end = info.byte_end;
            while end < source.len() && source.as_bytes()[end] == b' ' {
                end += 1;
            }
            if end < source.len() && source.as_bytes()[end] == b'\n' {
                end += 1;
            }
            edits.push(Edit::replace(info.byte_start, end, ""));
        }
        edits.push(Edit::insert(
            tag_at,
            format!("(elle/epoch {})\n", CURRENT_EPOCH),
        ));
    }

    Ok((edits, count))
}

pub(crate) mod edits;
mod lexical;
use edits::*;
pub(crate) use lexical::collect_lexical_edits;
mod help;

#[cfg(test)]
mod tests;
