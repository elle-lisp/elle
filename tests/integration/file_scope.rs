// audited: 2026-12-01
// File-scope compilation: a file is one letrec, and what its bindings capture
// at runtime depends on whether they are mutable.
//
// src/pipeline/overview.md

use crate::common::eval_source;
use elle::Value;

// ============================================================================
// SECTION 0: File-as-letrec pipeline (eval_file, compile_file, analyze_file)
// ============================================================================

/// Evaluate source through the file-as-letrec pipeline, with no stdlib, and
/// inspect the `Result` while its `Runtime` (and heap) is still alive, tearing
/// down only after `f` returns. A heap-valued result is a tagged pointer into the
/// runtime's region heap; handing it out past teardown dangles (see the module
/// note in `tests/common/mod.rs`). So inspect heap structure inside `f` and
/// return only OWNED data (scalars, `String`, counts).
///
/// Drives a `Runtime`, so the per-instance `CompileCtx` is heap-stable and the
/// VM is wired to it. These tests evaluate `(eval …)` forms, which reach the
/// cctx through the VM's pointer, so the cctx must outlive the call.
fn eval_file_source<R>(input: &str, f: impl FnOnce(Result<Value, String>) -> R) -> R {
    use elle::runtime::Runtime;

    let mut rt = Runtime::without_stdlib();
    let result = {
        let (vm, symbols, cctx) = rt.parts();
        elle::eval_file(input, symbols, vm, cctx, "<test>").map_err(|e| e.message())
    };
    f(result)
}

/// Helper: compile source through the file-as-letrec pipeline, and answer
/// whether it compiled. The unit is dropped with the runtime that compiled it,
/// so only the outcome leaves.
fn compile_file_source(input: &str) -> Result<(), String> {
    use elle::runtime::Runtime;

    let mut rt = Runtime::without_stdlib();
    let (_, symbols, cctx) = rt.parts();
    elle::compile_file(input, symbols, cctx, "<test>")
        .map(drop)
        .map_err(|e| e.message())
}

/// Like `eval_file_source`, with the stdlib loaded. The stdlib exports are
/// registered into this instance's `CompileCtx`, the same cctx `eval_file`
/// compiles with, so stdlib functions stay visible. A test that loads a module
/// uses `eval_source` instead: a load reads its file with `file/read`, which
/// parks on the scheduler that `eval_source` runs.
fn eval_file_source_with_stdlib<R>(input: &str, f: impl FnOnce(Result<Value, String>) -> R) -> R {
    use elle::runtime::Runtime;

    let mut rt = Runtime::new();
    let result = {
        let (vm, symbols, cctx) = rt.parts();
        elle::eval_file(input, symbols, vm, cctx, "<test>").map_err(|e| e.message())
    };
    f(result)
}

// Tests are split into themed subfiles wired via include!; each subfile
// opens with `use super::*;` so it sees the shared helpers and imports above.
mod pipeline {
    include!("file_scope/pipeline.rs");
}

mod captures {
    include!("file_scope/captures.rs");
}
