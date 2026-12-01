// audited: 2026-12-01
//! The library-versioning declarations: validate and strip the top-level
//! `(elle/version "X.Y.Z")` and `(elle/migration N ...)` forms.
//! docs/versioning.md

use crate::error::LResult;
use crate::syntax::{Syntax, SyntaxKind};

/// What a file declared: its version, and the majors it ships migrations
/// for. The rules themselves stay in the source — the consumer of a
/// migration reads the file's forms, not the compiler's model.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SemverMeta {
    pub version: Option<String>,
    pub migrations: Vec<u64>,
}

/// Validate and remove every version and migration declaration from the
/// file's top-level forms. Runs after epoch extraction and before epoch
/// migration, so the declarations never meet a rewrite rule.
pub fn extract_semver_directives(forms: &mut Vec<Syntax>) -> LResult<SemverMeta> {
    let mut meta = SemverMeta::default();
    let mut kept = Vec::with_capacity(forms.len());
    for form in std::mem::take(forms) {
        let SyntaxKind::List(items) = &form.kind else {
            kept.push(form);
            continue;
        };
        // The 1-ary literal form declares; the 0-ary call stays the
        // interpreter-version query and passes through untouched.
        if items.len() >= 2 && items[0].is_symbol("elle/version") {
            let SyntaxKind::String(version) = &items[1].kind else {
                return Err(form
                    .span
                    .compile_err("(elle/version ...) takes one literal string"));
            };
            if items.len() != 2 {
                return Err(form
                    .span
                    .compile_err("(elle/version ...) takes one literal string"));
            }
            if meta.version.is_some() {
                return Err(form
                    .span
                    .compile_err("duplicate (elle/version); a file declares one version"));
            }
            meta.version = Some(version.to_string());
            continue;
        }
        if !items.is_empty() && items[0].is_symbol("elle/migration") {
            let major = validate_migration(items, &form)?;
            if meta.migrations.contains(&major) {
                return Err(form.span.compile_err(format!(
                    "duplicate (elle/migration {}); one form per major",
                    major
                )));
            }
            meta.migrations.push(major);
            continue;
        }
        kept.push(form);
    }
    *forms = kept;
    Ok(meta)
}

/// The major a well-formed `(elle/migration N ...)` declares. The form
/// carries a positive major, an optional summary string, then at least
/// one rule from the vocabulary docs/versioning.md fixes.
fn validate_migration(items: &[Syntax], form: &Syntax) -> LResult<u64> {
    let major = match items.get(1).map(|s| &s.kind) {
        Some(SyntaxKind::Int(n)) if *n > 0 => *n as u64,
        _ => {
            return Err(form
                .span
                .compile_err("(elle/migration N ...) needs a positive major"))
        }
    };
    let mut rules = &items[2..];
    if let Some(SyntaxKind::String(_)) = rules.first().map(|s| &s.kind) {
        rules = &rules[1..];
    }
    if rules.is_empty() {
        return Err(form
            .span
            .compile_err(format!("(elle/migration {}) declares no rules", major)));
    }
    for rule in rules {
        validate_rule(rule)?;
    }
    Ok(major)
}

/// One rule against the vocabulary: rename, replace, remove, warn.
fn validate_rule(rule: &Syntax) -> LResult<()> {
    let SyntaxKind::List(items) = &rule.kind else {
        return Err(rule.span.compile_err("a migration rule is a list"));
    };
    let head = items.first().and_then(|s| s.as_symbol()).unwrap_or("");
    let shape_ok = match head {
        "rename" => {
            items.len() == 3 && items[1].as_symbol().is_some() && items[2].as_symbol().is_some()
        }
        "replace" => {
            items.len() == 3
                && matches!(&items[1].kind, SyntaxKind::List(call)
                    if call.first().and_then(|s| s.as_symbol()).is_some())
        }
        "remove" | "warn" => {
            items.len() == 3
                && items[1].as_symbol().is_some()
                && matches!(items[2].kind, SyntaxKind::String(_))
        }
        _ => {
            return Err(rule.span.compile_err(format!(
                "unknown migration rule '{}'; the vocabulary is \
                 rename, replace, remove, warn",
                head
            )))
        }
    };
    if !shape_ok {
        return Err(rule
            .span
            .compile_err(format!("malformed ({} ...) migration rule", head)));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
