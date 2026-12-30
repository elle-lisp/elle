// audited: 2026-12-30
//! The table rules of `elle rewrite`: the edits each makes over one file's text, merged, and the new epoch tag.
//!
//! docs/epochs.md
//! docs/impl/lexicon.md

use super::collect_lexical_edits;
use super::edits::{
    check_removals, collect_bracket_edits, collect_desugar_edits, collect_flatten_clause_edits,
    collect_flatten_edits, collect_millis_edits, collect_replace_edits, collect_unwrap_edits,
};
use crate::epoch::rules::{
    collapsed_renames, desugar_rules_in_range, flatten_clause_rules_in_range,
    flatten_rules_in_range, millis_rules_in_range, removals_in_range, replace_rules_in_range,
    unwrap_rules_in_range, Lexicon, CURRENT_EPOCH,
};
use crate::epoch::EpochInfo;
use crate::rewrite::edit::Edit;
use crate::rewrite::engine::collect_edits;
use crate::rewrite::rule::{RenameSymbol, RewriteRule};
use crate::rewrite::text::SourceText;
use std::collections::HashMap;

/// The edits of every rule but the epoch 16 fold and the epoch 18 rule, over
/// the source text, and the count of edits they make. The tag goes at
/// `tag_at`.
pub(super) fn rewrite_tables(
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
