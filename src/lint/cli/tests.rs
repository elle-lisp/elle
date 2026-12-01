// audited: 2026-12-01
//! The linter over a string: its exit status, and the errors one analysis reports.
//!
//! src/lint/README.md

use super::*;

#[test]
fn test_linter_creation() {
    let config = LintConfig::default();
    let linter = Linter::new(config);
    assert_eq!(linter.exit_code(), 0);
}

#[test]
fn test_lint_simple_code() {
    crate::value::arena::with_test_region(|| {
        let config = LintConfig {
            min_severity: Severity::Warning,
            ..Default::default()
        };
        let mut linter = Linter::new(config);

        let result = linter.lint_str("(+ 1 2)", "test.lisp");
        assert!(result.is_ok());
    });
}

// The counter-factual: a misplaced def, a read before initialization and a
// def that disagrees on `@` each ended the analysis. The lint reported that one
// error and dropped the undefined name before it and every error after it, so
// this file gave one diagnostic, the E001 of line 1 lost.
#[test]
fn one_lint_reports_every_def_and_name_error_in_order() {
    let source = "(nope1)
(defn f [c] (when c (def x 1)) x)
(defn g [] (println (var y 2)) y)
(def m 1)
(def @m 2)
(defn h [] (def k 1) (var k 2) k)
(defn r [] (def z (+ z 1)) z)
(defn s [] (def w w) w)
(nope2)
";
    crate::value::arena::with_test_region(|| {
        let mut linter = Linter::new(LintConfig::default());
        linter.lint_str(source, "test.lisp").unwrap();
        let errors: Vec<(usize, &str)> = linter
            .diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| (d.location.as_ref().map_or(0, |l| l.line), d.code.as_str()))
            .collect();
        // A misplaced def still binds, so the reads of x and y after it find
        // a binding and are no undefined name.
        assert_eq!(
            errors,
            [
                (1, "E001"),
                (2, "E006"),
                (3, "E006"),
                (5, "E008"),
                (6, "E008"),
                (7, "E007"),
                (8, "E007"),
                (9, "E001"),
            ]
        );
    });
}
