// audited: 2026-12-01
// A call whose callee the analysis cannot know takes Signal::unknown(), so no analysis claims silence it cannot prove.
//
// docs/signals/inference.md

use elle::primitives::register_primitives;
use elle::signals::Signal;
use elle::symbol::SymbolTable;
use elle::vm::VM;

fn setup() -> (SymbolTable, VM) {
    let mut symbols = SymbolTable::new();
    let mut vm = VM::new();
    let _signals = register_primitives(&mut vm, &mut symbols);
    (symbols, vm)
}

// Analyze `source` on `vm` with a fresh compile context over `vm`'s heap. The
// tests are analyze-only and stdlib-free, and no analysis shares compile-time
// state with another.
fn analyze(
    source: &str,
    symbols: &mut SymbolTable,
    vm: &mut VM,
    source_name: &str,
) -> Result<elle::pipeline::AnalyzeResult, String> {
    let mut cctx = elle::pipeline::CompileCtx::for_vm(vm, symbols);
    elle::pipeline::analyze(source, symbols, vm, &mut cctx, source_name).map_err(|e| e.message())
}

/// After assign, signal tracking is invalidated and the call uses the sound
/// conservative signal (Signal::unknown()).
#[test]
fn test_unsound_signal_after_set() {
    let (mut symbols, mut vm) = setup();
    let result = analyze(
        "(begin (var f (fn () 42)) (assign f (fn () (yield 1))) (f))",
        &mut symbols,
        &mut vm,
        "<test>",
    )
    .unwrap();

    assert_eq!(
        result.hir.signal,
        Signal::unknown(),
        "After assign, unknown callee defaults to Signal::unknown() (sound)"
    );
}

/// Calling a global that's not in primitive_signals uses the sound
/// conservative signal.
#[test]
fn test_unsound_signal_unknown_global() {
    let (mut symbols, mut vm) = setup();

    let result = analyze(
        "(begin (def gen (fn (x) (yield x))) (map gen (list 1 2 3)))",
        &mut symbols,
        &mut vm,
        "<test>",
    )
    .unwrap();

    assert_eq!(
        result.hir.signal,
        Signal::unknown(),
        "Call to unknown global is Signal::unknown() (sound)"
    );
}
