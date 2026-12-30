// audited: 2026-12-30
//! What `elle rewrite` prints about itself: its help, and every rule it applies (`--list-rules`).
//!
//! docs/epochs.md

use crate::epoch::rules::{migrations_in_range, MigrationRule, CURRENT_EPOCH};
use std::io::{self, Write};

/// Write what `f` writes to standard output, and answer the exit code. A
/// reader that closed the pipe first, as `head` does, ends the output with
/// no message; any other write error is reported.
pub(super) fn write_out(f: impl FnOnce(&mut dyn Write) -> io::Result<()>) -> i32 {
    let stdout = io::stdout();
    let mut out = stdout.lock();
    match f(&mut out).and_then(|()| out.flush()) {
        Ok(()) => 0,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => 0,
        Err(e) => {
            eprintln!("elle rewrite: cannot write to standard output: {e}");
            1
        }
    }
}

/// Write every migration rule up to the current epoch, tree rules and lexical
/// changes alike, each under the epoch that adds it and that epoch's summary.
pub(super) fn list_rules(out: &mut dyn Write) -> io::Result<()> {
    writeln!(
        out,
        "Epoch migration rules (current epoch: {}):",
        CURRENT_EPOCH
    )?;
    if CURRENT_EPOCH == 0 {
        return writeln!(out, "  (none — epoch 0)");
    }
    for migration in migrations_in_range(0, CURRENT_EPOCH) {
        writeln!(out)?;
        writeln!(out, "epoch {}: {}", migration.epoch, migration.summary)?;
        for rule in migration.rules {
            writeln!(out, "  {}", describe(rule))?;
        }
        for change in migration.lexical {
            writeln!(out, "  lexical: {} ({})", change.name, change.summary)?;
        }
    }
    Ok(())
}

/// One rule as `--list-rules` prints it: its kind, then what it rewrites.
fn describe(rule: &MigrationRule) -> String {
    match rule {
        MigrationRule::Rename { old, new } => format!("rename: {} → {}", old, new),
        MigrationRule::Remove { symbol, message } => format!("remove: {} ({})", symbol, message),
        MigrationRule::Replace {
            symbol,
            arity,
            template,
        } => format!("replace: {} (arity {}) → {}", symbol, arity, template),
        MigrationRule::Unwrap { symbol, message } => format!("unwrap:  {} ({})", symbol, message),
        MigrationRule::FlattenBindings { symbols } => format!(
            "flatten: {} (nested-pair → flat bindings)",
            symbols.join(", ")
        ),
        MigrationRule::FlattenClauses { symbols, .. } => format!(
            "flatten-clauses: {} (parenthesized → flat pairs)",
            symbols.join(", ")
        ),
        MigrationRule::Desugar { shorthand } => format!(
            "desugar: {:?} → ({} …)",
            shorthand,
            shorthand.shorthand_form().unwrap_or("?")
        ),
        MigrationRule::MillisToSeconds { symbols, arg } => {
            format!("seconds: {} ({})", symbols.join(", "), arg)
        }
        MigrationRule::FoldModule => {
            "fold-module: a module of several forms folds into its last fn form".to_string()
        }
        MigrationRule::DefsBeforeReads => "defs-before-reads: a function that reads a name \
                                           before its body's def of it is refused"
            .to_string(),
    }
}

/// Write the help `--help` asks for.
pub(super) fn print_help(out: &mut dyn Write) -> io::Result<()> {
    writeln!(out, "elle rewrite - Source-to-source rewriting tool")?;
    writeln!(out)?;
    writeln!(
        out,
        "Migrates Elle source files from older epochs to the current epoch"
    )?;
    writeln!(
        out,
        "(epoch {}). Applies symbol renames and structural replacements,",
        CURRENT_EPOCH
    )?;
    writeln!(
        out,
        "updates the (elle/epoch N) tag to the current epoch, and reports removed forms that need"
    )?;
    writeln!(out, "manual attention.")?;
    writeln!(out)?;
    writeln!(
        out,
        "A file with a form only its author can fix stays as written, old tag included."
    )?;
    writeln!(
        out,
        "Each such form is named on standard error, and the exit code is 1 in every mode."
    )?;
    writeln!(out, "Fix each one, then run elle rewrite again.")?;
    writeln!(out)?;
    writeln!(out, "Usage: elle rewrite [OPTIONS] <file...>")?;
    writeln!(out)?;
    writeln!(out, "Options:")?;
    writeln!(
        out,
        "  --check        Check if changes are needed (exit 1 if yes)"
    )?;
    writeln!(
        out,
        "  --dry-run      Show what would change without modifying files"
    )?;
    writeln!(out, "  --list-rules   List available rewrite rules")?;
    writeln!(
        out,
        "  --from N       Read a file that declares no epoch as epoch N"
    )?;
    writeln!(out, "  --help, -h     Show this help message")?;
    writeln!(out)?;
    writeln!(out, "Examples:")?;
    writeln!(out, "  elle rewrite script.lisp")?;
    writeln!(out, "  elle rewrite --check src/*.lisp")?;
    writeln!(out, "  elle rewrite --dry-run lib/*.lisp")
}
