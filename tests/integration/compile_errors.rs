// audited: 2026-12-01
// A compile answers its error with the error's kind and location, and the linter reports that kind's code there.
//
// src/error/overview.md
//
// The counter-factual: every entry point answered a String. An error the
// analyzer returned held "file:line:col: " in its text, and one it collected
// lost its location to `description()`. Read back as an LError, either one has
// the Generic kind and no location, and each test below fails on it.

use elle::error::{ErrorKind, LError};
use elle::lint::cli::{LintConfig, Linter};
use elle::lint::diagnostics::Severity;
use elle::runtime::Runtime;
use elle::SourceLoc;

/// `err` as an `LError`.
fn as_lerror(err: impl Into<LError>) -> LError {
    err.into()
}

/// The error `compile_file` answers for `source`, compiled as the file `name`.
fn file_error(source: &str, name: &str) -> LError {
    let mut rt = Runtime::new();
    let (_, symbols, cctx) = rt.parts();
    match elle::compile_file(source, symbols, cctx, name) {
        Ok(_) => panic!("{name} must not compile"),
        Err(err) => as_lerror(err),
    }
}

#[test]
fn an_error_the_analyzer_returns_keeps_its_kind_and_location() {
    let err = file_error("(def a 1)\n(letrec [x 1 x 2] x)", "w.lisp");
    assert_eq!(
        err.location,
        Some(SourceLoc::new("w.lisp", 2, 14)),
        "{err:?}"
    );
    match &err.kind {
        ErrorKind::CompileError { message } => assert!(
            message.starts_with("duplicate binding 'x'"),
            "the message states the fault, and no location: {message}"
        ),
        other => panic!("expected a CompileError, got {other:?}"),
    }
}

#[test]
fn an_error_the_analyzer_collects_keeps_its_location() {
    let err = file_error("(nosuch 1)", "u.lisp");
    assert_eq!(
        err.location,
        Some(SourceLoc::new("u.lisp", 1, 2)),
        "{err:?}"
    );
    assert!(
        matches!(&err.kind, ErrorKind::UndefinedVariable { name, .. } if name == "nosuch"),
        "expected an UndefinedVariable, got {err:?}"
    );
}

#[test]
fn a_form_the_reader_never_closes_is_an_unterminated_form() {
    let err = file_error("(+ 1", "r.lisp");
    assert_eq!(
        err.location,
        Some(SourceLoc::new("r.lisp", 1, 1)),
        "{err:?}"
    );
    assert!(
        matches!(err.kind, ErrorKind::UnterminatedForm { .. }),
        "expected an UnterminatedForm, got {err:?}"
    );
    assert_eq!(
        err.description(),
        "unterminated list (1 closing paren needed)"
    );
}

#[test]
fn eval_answers_a_compile_error_with_its_location() {
    let mut rt = Runtime::new();
    let (vm, symbols, cctx) = rt.parts();
    let err = match elle::eval("(letrec [x 1 x 2] x)", symbols, vm, cctx, "e.lisp") {
        Ok(_) => panic!("the form must not compile"),
        Err(err) => as_lerror(err),
    };
    assert_eq!(
        err.location,
        Some(SourceLoc::new("e.lisp", 1, 14)),
        "{err:?}"
    );
    assert!(
        matches!(err.kind, ErrorKind::CompileError { .. }),
        "expected a CompileError, got {err:?}"
    );
}

#[test]
fn the_linter_reports_a_returned_error_with_its_code_and_location() {
    let mut linter = Linter::new(LintConfig::default());
    linter
        .lint_str("(def a 1)\n(letrec [x 1 x 2] x)", "w.lisp")
        .expect("a failed analysis is a diagnostic, not a failure to lint");
    let diagnostics = linter.diagnostics();
    let error = diagnostics
        .iter()
        .find(|d| d.severity == Severity::Error)
        .expect("the analysis error is a diagnostic");
    assert_eq!(error.code, "E004", "the compile-error code: {error:?}");
    assert_eq!(error.location, Some(SourceLoc::new("w.lisp", 2, 14)));
    assert!(
        error.message.contains("duplicate binding 'x'"),
        "{}",
        error.message
    );
}

/// What the prompt writes to stderr for the lines of `input`.
fn prompt_stderr(input: &str) -> String {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_elle"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run elle");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write stdin");
    let out = child.wait_with_output().expect("elle output");
    String::from_utf8(out.stderr).expect("utf-8")
}

/// The prompt prints a compile error as the error renders: its location on a
/// line of its own, then one mark before what is wrong. The counter-factual
/// marked the rendered text again, and the location line began with a mark.
#[test]
fn the_prompt_prints_a_compile_error_with_one_mark() {
    let stderr = prompt_stderr("(+ 1 nosuch)\n");
    assert!(
        stderr.contains("  at <repl>:1:6\n✗ undefined variable: nosuch"),
        "{stderr:?}"
    );
    assert_eq!(stderr.matches('✗').count(), 1, "{stderr:?}");
}
