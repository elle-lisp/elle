// audited: 2026-12-01
//! The linter `elle lint` drives: its configuration, the diagnostics of each file it reads, and their output.
//!
//! src/lint/README.md

use crate::analyze_file;
use crate::lint::diagnostics::{Diagnostic, Severity};
use crate::runtime::Runtime;

/// Main linter configuration
#[derive(Debug, Clone)]
pub struct LintConfig {
    pub min_severity: Severity,
    pub format: OutputFormat,
}

#[derive(Debug, Clone)]
pub enum OutputFormat {
    Human,
    Json,
}

impl Default for LintConfig {
    fn default() -> Self {
        Self {
            min_severity: Severity::Info,
            format: OutputFormat::Human,
        }
    }
}

/// A diagnostic and the path the linter was given for its file. A rule's
/// location carries no file, so the output names this path instead.
struct Finding {
    file: String,
    diagnostic: Diagnostic,
}

/// Main linter instance
pub struct Linter {
    config: LintConfig,
    findings: Vec<Finding>,
}

impl Linter {
    pub fn new(config: LintConfig) -> Self {
        Self {
            config,
            findings: Vec::new(),
        }
    }

    /// Lint Elle code from a string.
    ///
    /// Drives a full [`Runtime`] per call, as file-run, the REPL and embedding
    /// do: primitives and stdlib on construction, and the teardown sweep that
    /// frees every region on drop (docs/impl/region/rules.md).
    pub fn lint_str(&mut self, code: &str, filename: &str) -> Result<(), String> {
        let mut rt = Runtime::new();
        let (vm, symbols, cctx) = rt.parts();

        // Use pipeline: parse -> expand -> analyze -> HIR
        let source_name = if filename.is_empty() {
            "<lint>"
        } else {
            filename
        };
        let mut found = Vec::new();
        match analyze_file(code, symbols, vm, cctx, source_name) {
            Ok(analysis) => {
                found.extend(
                    analysis
                        .errors
                        .iter()
                        .map(|e| Diagnostic::from_error(e, source_name)),
                );
                found.extend(crate::lint::lint_analysis(&analysis, rt.symbols()));
            }
            // A fatal analysis error is a diagnostic, not a failure to lint.
            Err(e) => found.push(Diagnostic::from_error(&e, source_name)),
        }

        self.findings
            .extend(found.into_iter().map(|diagnostic| Finding {
                file: source_name.to_string(),
                diagnostic,
            }));
        Ok(())
    }

    /// Lint a file
    pub fn lint_file(&mut self, path: &str) -> Result<(), String> {
        let content =
            std::fs::read_to_string(path).map_err(|e| format!("Failed to read file: {}", e))?;

        self.lint_str(&content, path)
    }

    /// Every diagnostic, in the order the files were linted.
    pub fn diagnostics(&self) -> Vec<&Diagnostic> {
        self.findings.iter().map(|f| &f.diagnostic).collect()
    }

    /// The text `elle lint` prints, each line ended by a newline.
    pub fn format_output(&self) -> String {
        match self.config.format {
            OutputFormat::Human => self.format_human(),
            OutputFormat::Json => self.format_json(),
        }
    }

    /// The findings at or above the configured level.
    fn shown(&self) -> impl Iterator<Item = &Finding> {
        self.findings
            .iter()
            .filter(|f| f.diagnostic.severity >= self.config.min_severity)
    }

    fn format_human(&self) -> String {
        self.shown()
            .map(|f| f.diagnostic.format_human(&f.file))
            .collect()
    }

    fn format_json(&self) -> String {
        let diagnostics: Vec<_> = self
            .shown()
            .map(
                |Finding {
                     file,
                     diagnostic: d,
                 }| {
                    let (line, col) = match &d.location {
                        Some(loc) => (loc.line as u32, loc.col as u32),
                        None => (0, 0),
                    };
                    serde_json::json!({
                        "file": file,
                        "severity": d.severity.to_string(),
                        "code": d.code,
                        "rule": d.rule,
                        "message": d.message,
                        "line": line,
                        "column": col,
                        "suggestions": d.suggestions,
                    })
                },
            )
            .collect();

        let json = serde_json::json!({ "diagnostics": diagnostics });
        format!("{:#}\n", json)
    }

    /// The exit status, from the findings at or above the configured level:
    /// 1 for an error, 2 for warnings alone, 0 otherwise.
    pub fn exit_code(&self) -> i32 {
        match self.shown().map(|f| f.diagnostic.severity).max() {
            Some(Severity::Error) => 1,
            Some(Severity::Warning) => 2,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests;
