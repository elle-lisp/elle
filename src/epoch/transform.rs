// audited: 2026-12-30
//! Syntax tree migration: every table rule in an epoch range in one walk, then a module's fold and the epoch 18 rule.
//!
//! docs/epochs.md
//!
//! Walks a syntax tree and applies the table rules in a single pass. Renames
//! are O(1) per symbol node (hash lookup). Replacements match call forms by
//! head symbol and arity, then restructure using a template. The tree is
//! walked once regardless of how many epochs are being crossed. A module's
//! forms then fold into its last `fn` form (`super::fold`). The epoch 18
//! rule reads each body of the folded tree, and changes nothing
//! (`super::forward`).

use crate::error::{LError, LResult};
use crate::syntax::{Span, Syntax, SyntaxArena, SyntaxKind};
use std::collections::HashMap;

use super::forward::Refusal;
use super::rules::{
    collapsed_renames, flatten_clause_rules_in_range, flatten_rules_in_range,
    millis_rules_in_range, removals_in_range, replace_rules_in_range, unwrap_rules_in_range,
    TimeArg,
};

mod seconds;
use seconds::to_seconds;

/// Every rule the walk applies, collected for one epoch range.
///
/// The tables travel together through the whole recursion, and several of them
/// are `HashMap<&str, &str>`. Passed positionally, they could be swapped
/// at a call site with no compile error, and a rename table read as removals
/// would reject every migrated symbol. Naming the fields removes that. Build
/// one with [`Rules::for_range`]; the tests build partial sets field by field
/// from [`Rules::none`].
#[derive(Default)]
pub(super) struct Rules<'a> {
    pub renames: HashMap<&'a str, &'a str>,
    pub removals: HashMap<&'a str, &'a str>,
    pub replaces: Vec<(&'a str, usize, &'a str)>,
    pub unwraps: HashMap<&'a str, &'a str>,
    pub flattens: Vec<&'a str>,
    pub flatten_clauses: Vec<(&'a str, usize)>,
    pub millis: HashMap<&'a str, TimeArg>,
}

impl Rules<'static> {
    /// The rules that apply when crossing from `from_epoch` to `to_epoch`.
    pub(super) fn for_range(from_epoch: u64, to_epoch: u64) -> Self {
        Rules {
            renames: collapsed_renames(from_epoch, to_epoch),
            removals: removals_in_range(from_epoch, to_epoch),
            replaces: replace_rules_in_range(from_epoch, to_epoch),
            unwraps: unwrap_rules_in_range(from_epoch, to_epoch),
            flattens: flatten_rules_in_range(from_epoch, to_epoch),
            flatten_clauses: flatten_clause_rules_in_range(from_epoch, to_epoch),
            millis: millis_rules_in_range(from_epoch, to_epoch),
        }
    }
}

impl Rules<'_> {
    /// No rules at all — the walk rewrites nothing.
    ///
    /// `doc` joins `test` in the gate because a doc build does not set `test`,
    /// so rustdoc would not see the item the `Rules` docs link to. CI runs
    /// rustdoc with `-D warnings`, which turns that dangling link into an error.
    #[cfg(any(test, doc))]
    pub(super) fn none() -> Self {
        Rules::default()
    }

    /// True when no rule of any kind applies, so the walk can be skipped.
    fn is_empty(&self) -> bool {
        self.renames.is_empty()
            && self.removals.is_empty()
            && self.replaces.is_empty()
            && self.unwraps.is_empty()
            && self.flattens.is_empty()
            && self.flatten_clauses.is_empty()
            && self.millis.is_empty()
    }
}

/// Migrate syntax forms from `from_epoch` to `to_epoch`.
///
/// Applies all renames and replacements in one pass. Last, it refuses a
/// function that reads a name before its body's def of it
/// (`super::forward`). Returns the number of nodes rewritten. Returns `Err`
/// if a removed form is encountered, or a forward read.
pub fn migrate(
    arena: &SyntaxArena,
    forms: &mut Vec<Syntax>,
    from_epoch: u64,
    to_epoch: u64,
) -> LResult<usize> {
    migrate_unit(arena, forms, from_epoch, to_epoch, Unit::Program)
}

/// Migrate a module's forms from `from_epoch` to `to_epoch`, as [`migrate`]
/// does a program's. After the table rules, the forms of an old module fold
/// into its last `fn` form (`super::fold`).
pub fn migrate_module(
    arena: &SyntaxArena,
    forms: &mut Vec<Syntax>,
    from_epoch: u64,
    to_epoch: u64,
) -> LResult<usize> {
    migrate_unit(arena, forms, from_epoch, to_epoch, Unit::Module)
}

/// What a file's forms are to the loader that reads them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit {
    Program,
    Module,
}

fn migrate_unit(
    arena: &SyntaxArena,
    forms: &mut Vec<Syntax>,
    from_epoch: u64,
    to_epoch: u64,
    unit: Unit,
) -> LResult<usize> {
    let count = apply_rules(arena, forms, from_epoch, to_epoch, unit)?;
    match refused_reads(forms, from_epoch, to_epoch).first() {
        Some(refusal) => Err(refusal.span.compile_err(refusal.message.clone())),
        None => Ok(count),
    }
}

/// Each forward read in a file's `forms`, written at `from_epoch`: every read
/// [`migrate`] would refuse, where that one names the first. A read stands
/// where the reader found it, or at the form around it that a `Replace` rule
/// built anew. The forms are left migrated.
pub(crate) fn forward_reads(
    arena: &SyntaxArena,
    forms: &mut Vec<Syntax>,
    from_epoch: u64,
    to_epoch: u64,
    unit: Unit,
) -> LResult<Vec<Refusal>> {
    apply_rules(arena, forms, from_epoch, to_epoch, unit)?;
    Ok(refused_reads(forms, from_epoch, to_epoch))
}

/// The epoch 18 rule over migrated `forms`, when the range crosses it.
fn refused_reads(forms: &[Syntax], from_epoch: u64, to_epoch: u64) -> Vec<Refusal> {
    if super::forward::applies(from_epoch, to_epoch) {
        super::forward::refusals(forms)
    } else {
        Vec::new()
    }
}

/// Apply every table rule, then a module's fold.
fn apply_rules(
    arena: &SyntaxArena,
    forms: &mut Vec<Syntax>,
    from_epoch: u64,
    to_epoch: u64,
    unit: Unit,
) -> LResult<usize> {
    let rules = Rules::for_range(from_epoch, to_epoch);
    let mut count = 0;
    if !rules.is_empty() {
        for form in forms.iter_mut() {
            count += rewrite_node(arena, form, &rules)?;
        }
    }
    if unit == Unit::Module && super::fold::applies(from_epoch, to_epoch) {
        count += super::fold::apply(arena, forms);
    }
    Ok(count)
}

/// Recursively rewrite a single syntax node, in place.
///
/// Writing through the tree is legal here because the forms come straight
/// from the reader and nobody else holds them: migration runs before
/// expansion, which is where sharing begins (docs/impl/syntax.md). A rewrite
/// that changes a node's shape still allocates its new child slice in `arena`
/// — a region slice is fixed-length once built.
pub(super) fn rewrite_node(
    arena: &SyntaxArena,
    syntax: &mut Syntax,
    rules: &Rules<'_>,
) -> LResult<usize> {
    let Rules {
        renames,
        removals,
        replaces,
        unwraps,
        flattens,
        flatten_clauses,
        millis,
    } = rules;
    let mut count = 0;

    // Check for FlattenClauses match: (cond (test body) ...) → (cond test body ...)
    // and (match val (pat body) ...) → (match val pat body ...)
    if !flatten_clauses.is_empty() {
        let mut rebuilt: Option<Vec<Syntax>> = None;
        if let SyntaxKind::List(items) = &syntax.kind {
            if let Some(head_sym) = items.first().and_then(|s| s.as_symbol()) {
                if let Some(&(_, skip)) = flatten_clauses.iter().find(|(s, _)| *s == head_sym) {
                    let clause_start = 1 + skip; // skip head symbol + skip args
                    if items.len() > clause_start {
                        let mut new_items: Vec<Syntax> = items[..clause_start].to_vec();
                        let mut changed = false;
                        for clause in &items[clause_start..] {
                            if let Some(parts) = clause.as_list_or_tuple() {
                                if parts.is_empty() {
                                    continue;
                                }
                                // (else body) in cond → just the body as trailing default
                                if parts[0].as_symbol() == Some("else") {
                                    if parts.len() == 2 {
                                        new_items.push(parts[1]);
                                    } else if parts.len() > 2 {
                                        new_items.push(begin_form(arena, clause.span, &parts[1..]));
                                    }
                                    changed = true;
                                    continue;
                                }
                                // 2-element clause: (test body) → test body
                                if parts.len() == 2 {
                                    new_items.push(parts[0]);
                                    new_items.push(parts[1]);
                                    changed = true;
                                } else if parts.len() > 2 {
                                    // Multi-element: (pat body1 body2) → pat (begin body1 body2)
                                    // But check for 'when' guard in match:
                                    // (pat when guard body) → pat when guard body
                                    new_items.push(parts[0]);
                                    if parts.len() >= 3 && parts[1].as_symbol() == Some("when") {
                                        // Guard: splice all remaining elements
                                        new_items.extend_from_slice(&parts[1..]);
                                    } else {
                                        // Multi-body: wrap in begin
                                        new_items.push(begin_form(arena, clause.span, &parts[1..]));
                                    }
                                    changed = true;
                                } else {
                                    // Single-element clause — shouldn't happen, pass through
                                    new_items.push(*clause);
                                }
                            } else {
                                // Not a parenthesized clause — already flat, pass through
                                new_items.push(*clause);
                            }
                        }
                        if changed {
                            rebuilt = Some(new_items);
                        }
                    }
                }
            }
        }
        if let Some(new_items) = rebuilt {
            syntax.kind = SyntaxKind::List(arena.nodes(&new_items));
            count += 1;
        }
    }

    // Check for FlattenBindings match: (let|letrec [[p1 v1] [p2 v2] ...] body...)
    // Detect nested-pair format and flatten to (let|letrec [p1 v1 p2 v2 ...] body...)
    if !flattens.is_empty() {
        let mut flattened: Option<Vec<Syntax>> = None;
        if let SyntaxKind::List(items) = &syntax.kind {
            if let Some(head_sym) = items.first().and_then(|s| s.as_symbol()) {
                if flattens.contains(&head_sym) && items.len() >= 2 {
                    if let SyntaxKind::Array(bindings) | SyntaxKind::List(bindings) = &items[1].kind
                    {
                        // Detect nested-pair format: every child is a 2-element list/array
                        let all_pairs = !bindings.is_empty()
                            && bindings.iter().all(|b| {
                                matches!(&b.kind, SyntaxKind::List(v) | SyntaxKind::Array(v) if v.len() == 2)
                            });
                        if all_pairs {
                            // Flatten: splice each pair's contents into parent
                            let mut flat = Vec::with_capacity(bindings.len() * 2);
                            for binding in bindings.iter() {
                                flat.extend_from_slice(binding.kind.children());
                            }
                            flattened = Some(flat);
                        }
                    }
                }
            }
        }
        if let Some(flat) = flattened {
            let slice = arena.nodes(&flat);
            let bindings = &mut syntax.children_mut()[1];
            bindings.kind = match bindings.kind {
                SyntaxKind::Array(_) => SyntaxKind::Array(slice),
                _ => SyntaxKind::List(slice),
            };
            count += 1;
        }
    }

    // Check for Unwrap match: (symbol (fn [] body...)) → (begin body...)
    if let SyntaxKind::List(items) = &syntax.kind {
        if let Some(head_sym) = items.first().and_then(|s| s.as_symbol()) {
            if let Some(message) = unwraps.get(head_sym) {
                // Must be exactly 2 items: (symbol (fn [] body...))
                if items.len() == 2 {
                    if let SyntaxKind::List(lambda_items) = &items[1].kind {
                        // Check (fn [] body...) or (fn () body...)
                        let is_fn = lambda_items
                            .first()
                            .and_then(|s| s.as_symbol())
                            .is_some_and(|s| s == "fn");
                        let has_empty_params = lambda_items.get(1).is_some_and(|p| {
                            matches!(&p.kind, SyntaxKind::List(v) | SyntaxKind::Array(v) if v.is_empty())
                        });
                        if is_fn && has_empty_params && lambda_items.len() >= 3 {
                            let body: Vec<Syntax> = lambda_items[2..].to_vec();
                            let span = syntax.span;
                            if body.len() == 1 {
                                syntax.kind = body[0].kind;
                            } else {
                                syntax.kind = begin_form(arena, span, &body).kind;
                            }
                            count += 1;
                            count += rewrite_node(arena, syntax, rules)?;
                            return Ok(count);
                        }
                    }
                }
                // Pattern didn't match — error like Remove
                return Err(syntax.span.compile_err(format!(
                    "epoch migration error: `{}` — {}",
                    head_sym, message
                )));
            }
        }
    }

    // Check for Replace match on list forms before the main match. A symbol
    // may carry one rule per arity, so the lookup matches both.
    if let SyntaxKind::List(items) = &syntax.kind {
        if let Some(head_sym) = items.first().and_then(|s| s.as_symbol()) {
            let arity = items.len() - 1;
            if let Some(&(_, _, template)) = replaces
                .iter()
                .find(|(s, a, _)| *s == head_sym && *a == arity)
            {
                let args: Vec<Syntax> = items[1..].to_vec();
                let span = syntax.span;
                let replacement = instantiate_template(arena, template, &args, &span)?;
                syntax.kind = replacement.kind;
                count += 1;
                // The replacement is rewritten once. Its elements are walked,
                // so renames and nested replacements still apply, but the node
                // itself is not matched again: a template that keeps its head,
                // as `(squelch $2 $1)` does, would match forever.
                for item in syntax.children_mut() {
                    count += rewrite_node(arena, item, rules)?;
                }
                return Ok(count);
            }
        }
    }

    // A duration rule is matched by the head as the source wrote it, before
    // the recursion below renames that head. It is applied after the recursion,
    // so the value it converts is already migrated and is never visited again.
    let duration = match &syntax.kind {
        SyntaxKind::List(items) => items
            .first()
            .and_then(|s| s.as_symbol())
            .and_then(|head| millis.get(head))
            .copied(),
        _ => None,
    };

    match &mut syntax.kind {
        SyntaxKind::Symbol(name) => {
            if let Some(msg) = removals.get(name.as_str()) {
                return Err(syntax.span.compile_err(format!(
                    "epoch migration error: `{}` has been removed — {}",
                    name, msg
                )));
            }
            if let Some(new_name) = renames.get(name.as_str()) {
                *name = arena.text(new_name);
                count += 1;
            }
        }

        // Don't rewrite inside quotes — quoted symbols are data. Every other
        // compound recurses into its children; atoms report none, and a
        // quasiquote template does recurse, so generated code uses current
        // names.
        SyntaxKind::Quote(_) => {}

        _ => {
            for item in syntax.children_mut() {
                count += rewrite_node(arena, item, rules)?;
            }
        }
    }

    if let Some(place) = duration {
        count += to_seconds(arena, syntax, place)?;
    }

    Ok(count)
}

/// A `(begin body…)` form spanned at `span`.
fn begin_form(arena: &SyntaxArena, span: Span, body: &[Syntax]) -> Syntax {
    let mut items = Vec::with_capacity(body.len() + 1);
    items.push(Syntax::symbol(arena, "begin", span));
    items.extend_from_slice(body);
    Syntax::list(arena, &items, span)
}

/// Parse a template string and substitute `$N` placeholders with argument nodes.
fn instantiate_template(
    arena: &SyntaxArena,
    template: &str,
    args: &[Syntax],
    span: &Span,
) -> LResult<Syntax> {
    // Build the instantiated source by replacing $N with Display output
    // of each argument. Iterate in reverse so $10 is replaced before $1.
    let mut source = template.to_string();
    for (i, arg) in args.iter().enumerate().rev() {
        let placeholder = format!("${}", i + 1);
        source = source.replace(&placeholder, &arg.to_string());
    }

    let mut parsed =
        crate::reader::read_syntax(*arena, &source, "<epoch-template>").map_err(|e| {
            LError::compile_error(format!("epoch migration template error: {}", e.message()))
                .with_location(span.to_source_loc())
        })?;

    set_span_recursive(&mut parsed, span);
    Ok(parsed)
}

/// Propagate a span onto all nodes in a tree so error messages point
/// to the original source location.
fn set_span_recursive(syntax: &mut Syntax, span: &Span) {
    syntax.span = *span;
    for item in syntax.children_mut() {
        set_span_recursive(item, span);
    }
}

#[cfg(test)]
mod tests;
