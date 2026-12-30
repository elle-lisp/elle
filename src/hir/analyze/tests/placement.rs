// audited: 2026-12-30
//! Every entry point that expands macros names a misplaced `def`'s macro call by the macro.
//!
//! docs/bindings.md
//! src/syntax/expand/overview.md
//!
//! Each entry point builds an analyzer of its own, and hands it the expander's
//! table of macro calls. The counter-factual is one that does not: its message
//! names the `if` that a `when` expands to.

use crate::error::LResult;
use crate::pipeline::{self, CompileCtx};
use crate::runtime::Runtime;
use crate::symbol::SymbolTable;
use crate::vm::VM;

const MISPLACED: &str = "(fn [c] (when c (def x 1)) 2)";

/// The message of the error `run` meets on a fresh instance.
fn refusal<T>(
    run: impl FnOnce(&mut VM, &mut SymbolTable, &mut CompileCtx) -> LResult<T>,
) -> String {
    let mut rt = Runtime::new();
    let (vm, symbols, cctx) = rt.parts();
    match run(vm, symbols, cctx) {
        Ok(_) => panic!("the misplaced def compiled"),
        Err(err) => err.message(),
    }
}

/// Assert that `message` places the def in the form `name` heads.
fn names(message: &str, name: &str) {
    let place = format!("stands in the ({name} ...) form at");
    assert!(
        message.contains(&place),
        "expected {place:?} in {message:?}"
    );
}

#[test]
fn a_compiled_form_names_the_macro() {
    let message = refusal(|_, symbols, cctx| pipeline::compile(MISPLACED, symbols, cctx, "<p>"));
    names(&message, "when");
}

#[test]
fn a_compiled_file_names_the_macro() {
    let message =
        refusal(|_, symbols, cctx| pipeline::compile_file(MISPLACED, symbols, cctx, "<p>"));
    names(&message, "when");
}

#[test]
fn a_file_compiled_to_lir_names_the_macro() {
    let message = refusal(|_, symbols, cctx| {
        pipeline::compile_file_to_lir(MISPLACED, symbols, cctx, "<p>").map(drop)
    });
    names(&message, "when");
}

#[test]
fn an_evaluated_form_names_the_macro() {
    let message = refusal(|vm, symbols, cctx| pipeline::eval(MISPLACED, symbols, vm, cctx, "<p>"));
    names(&message, "when");
}

#[test]
fn an_analyzed_form_names_the_macro() {
    let message = refusal(|vm, symbols, cctx| {
        let mut out = pipeline::analyze(MISPLACED, symbols, vm, cctx, "<p>")?;
        out.errors.pop().map_or(Ok(()), Err)
    });
    names(&message, "when");
}

#[test]
fn an_analyzed_file_names_the_macro() {
    let message = refusal(|vm, symbols, cctx| {
        let mut out = pipeline::analyze_file(MISPLACED, symbols, vm, cctx, "<p>")?;
        out.errors.pop().map_or(Ok(()), Err)
    });
    names(&message, "when");
}

#[test]
fn a_macro_body_names_the_macro_it_calls() {
    let source = "(defmacro m [c] (begin (unless c (def x 1)) c))\n(m 1)";
    let message = refusal(|_, symbols, cctx| pipeline::compile_file(source, symbols, cctx, "<p>"));
    names(&message, "unless");
}

/// A transformer compiles in the middle of its unit's expansion, and expands
/// macro calls of its own. The counter-factual is one table for both, which
/// the transformer's compile takes, so the unit's own calls lose their names.
#[test]
fn a_transformer_compiled_inside_the_call_leaves_its_name() {
    let source = "(defmacro m [c] (when true c))\n(fn [c] (when c (def x (m 1))) 2)";
    let message = refusal(|_, symbols, cctx| pipeline::compile_file(source, symbols, cctx, "<p>"));
    names(&message, "when");
}

/// A datum has no spans, so every form of it stands at one place. A name
/// recorded there would be given to a form the author wrote.
#[test]
fn an_evaluated_datum_keeps_the_name_of_the_form_it_wrote() {
    let source = "(eval '(fn [c] (when c 1) (if c (def x 1) 2)))";
    let message = refusal(|vm, symbols, cctx| pipeline::eval_all(source, symbols, vm, cctx, "<p>"));
    names(&message, "if");
}
