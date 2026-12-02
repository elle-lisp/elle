// audited: 2026-12-01
//! Each entry point that lowers refuses the first error analysis collected, with its kind and its location.
//!
//! src/pipeline/overview.md

use super::*;
use crate::error::{ErrorKind, LError};

/// What `compile` answers for `src`, which must not compile.
fn compile_refusal(src: &str) -> LError {
    let mut symbols = SymbolTable::new();
    let mut cctx = CompileCtx::new(&mut symbols);
    match compile(src, &mut symbols, &mut cctx, "<test>") {
        Ok(_) => panic!("{src} compiled"),
        Err(e) => e,
    }
}

/// The name an undefined-variable error names, or `None` for another kind.
fn undefined_name(err: &LError) -> Option<&str> {
    match &err.kind {
        ErrorKind::UndefinedVariable { name, .. } => Some(name),
        _ => None,
    }
}

/// An undefined name is an error analysis collects and goes on from. The
/// counter-factual is the poison node it leaves reaching the lowerer, which
/// answers "internal: error poison node in lowerer" and names no source.
#[test]
fn compile_reports_the_undefined_name_it_collected() {
    let err = compile_refusal("(nope 1)");
    assert_eq!(undefined_name(&err), Some("nope"), "got: {err}");
}

/// The same refusal when the name stands in a branch that never runs. The
/// counter-factual compiled the form: no stage met the poison node, so the
/// error was lost.
#[test]
fn compile_reports_a_collected_error_in_a_dead_branch() {
    let err = compile_refusal("(if false (nope) 1)");
    assert_eq!(undefined_name(&err), Some("nope"), "got: {err}");
}

/// A file and a form run through `eval` answer the collected error itself, as
/// `compile` does: its kind, and the place it names in its fields.
#[test]
fn every_entry_point_answers_the_collected_error() {
    let mut rt = crate::runtime::Runtime::new();
    let (vm, symbols, cctx) = rt.parts();
    let file = compile_file("(nope 1)", symbols, cctx, "<test>").map(|_| ());
    let form = crate::pipeline::eval("(nope 1)", symbols, vm, cctx, "<test>").map(|_| ());
    for (entry, out) in [("compile_file", file), ("eval", form)] {
        let err = out.expect_err("an undefined name does not compile");
        assert_eq!(
            undefined_name(&err),
            Some("nope"),
            "{entry} answered: {err}"
        );
        let loc = err.location.as_ref().expect("the error has a location");
        assert_eq!((loc.file.as_str(), loc.line), ("<test>", 1), "{entry}");
    }
}
