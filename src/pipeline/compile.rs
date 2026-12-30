// audited: 2026-12-30
//! The bytecode and FHIR compile entry points, and the lowering they share.
//!
//! src/pipeline/overview.md
//! docs/pipeline.md
//! docs/impl/syntax.md

use super::{CompileCtx, Layer};
use crate::error::LResult;
use crate::hir::{classify_form, Analyzer, BindingArena, FileForm};
use crate::lir::{Emitter, Lowerer};
use crate::reader::{read_syntax, read_syntax_all_for};
use crate::symbol::SymbolTable;
use crate::syntax::{Span, Syntax, SyntaxArena, SyntaxKind, UnitTag};
use crate::value::CodeUnit;

mod frontend;
mod include;
mod lir;
mod transforms;
pub use include::*;
pub use lir::*;
pub use transforms::*;

// The shared front end lives in `frontend`; these are the entry points the
// per-backend lowering wrappers below reach for. `Frontend` names the fields
// those wrappers destructure.
use frontend::{
    compile_file_frontend, compile_file_frontend_xform, compile_syntaxes_frontend_xform, Frontend,
};

/// Run `f` under a fresh transient region on `heap`, freeing it when `f`
/// returns. `heap` is this compilation's own heap: `cctx.heap_ptr()`, the macro
/// VM's heap, which is the owning instance's when built with `new_with_heap`.
/// So the per-compilation scratch, anything bare-allocated while reading,
/// expanding and analyzing, lands in the same region store as the macro
/// expander's allocations. The macro expander mints its own per-expansion
/// transient (`expand_macro_call`), so nothing the surviving compile result
/// references lives in this region.
///
/// This region is also the unit's **syntax working arena**: `f` receives it as
/// a [`SyntaxArena`], and the parsed tree, every intermediate expansion, and
/// the expanded tree are born in it. Nothing that outlives the unit points
/// into it: a macro copies its parameter list and template into a region of
/// its own when it is defined, and a syntax `Value` owns its own copy.
fn with_syntax_arena<R>(
    heap: *mut crate::value::fiberheap::FiberHeap,
    f: impl FnOnce(SyntaxArena) -> R,
) -> R {
    let arena = SyntaxArena::mint(unsafe { &mut *heap });
    let out = f(arena);
    unsafe { (*heap).decref_region_if_present(arena.region()) };
    out
}

/// Compile one form of source code to bytecode.
///
/// Expansion runs on the compile context's macro VM with a clone of its
/// expander, so a macro the form defines does not persist past this compile.
pub fn compile(
    source: &str,
    symbols: &mut SymbolTable,
    cctx: &mut CompileCtx,
    source_name: &str,
) -> LResult<CodeUnit> {
    with_syntax_arena(cctx.heap_ptr(), |arena| {
        compile_inner(arena, source, symbols, cctx, source_name)
    })
}

fn compile_inner(
    arena: SyntaxArena,
    source: &str,
    symbols: &mut SymbolTable,
    cctx: &mut CompileCtx,
    source_name: &str,
) -> LResult<CodeUnit> {
    // Phase 1: Parse to Syntax
    let syntax = read_syntax(arena, source, source_name)?;
    let unit = UnitTag::of(source_name, std::slice::from_ref(&syntax));

    // Phase 2: Macro expansion (the compile context's macro VM)
    let (expanded, meta, core_env, calls) = cctx.with_macro_expansion(
        arena,
        Layer::Instance,
        unit,
        |macro_vm, mut expander, meta| {
            let expanded = expander.expand(syntax, symbols, macro_vm)?;
            let calls = expander.take_macro_calls();
            Ok::<_, crate::error::LError>((expanded, meta, expander.core_env.clone(), calls))
        },
    )?;

    // Phase 3: Analyze to HIR with interprocedural signal and arity tracking
    let mut arena = BindingArena::new();
    let mut analyzer = Analyzer::new_with_primitives(
        symbols,
        &mut arena,
        meta.signals.clone(),
        meta.arities.clone(),
    );
    analyzer.bind_primitives(&meta);
    analyzer.set_macro_calls(calls);
    if !core_env.is_empty() {
        analyzer.bind_compile_time_env(&core_env, true);
    }
    let mut analysis = analyzer.analyze(&expanded)?;
    super::refuse_collected(&analysis.errors)?;
    let prim_values = analyzer.primitive_values().clone();
    drop(analyzer);

    // Phase 3.5: regularize the analyzed HIR; `crate::hir::regularize` names
    // its passes and their order.
    let types = crate::hir::regularize(
        &mut analysis.hir,
        &mut arena,
        symbols,
        &prim_values,
        cctx.graft(),
    )?;

    // Phase 4: Lower to LIR with intrinsic specialization
    let pc = crate::lir::intrinsics::PrimitiveClassification::new(&meta);
    let region_info =
        crate::hir::analyze_regions_with(&analysis.hir, &arena, pc.call_classification.clone());
    if crate::config::get().trace_bits() & crate::config::trace_bits::REGIONS != 0 {
        eprintln!(
            "[trace:regions] compile:\n{}",
            crate::hir::format_regions(&region_info, &arena, Some(symbols))
        );
    }
    let mut lowerer = Lowerer::new(&arena)
        .with_heap(unsafe { &mut *cctx.heap_ptr() })
        .with_symbols(symbols)
        .with_primitive_classification(pc)
        .with_primitive_values(prim_values)
        .with_region_info(region_info)
        .with_type_info(types);
    let lir_module = lowerer.lower(&analysis.hir)?;

    // Phase 5: Emit bytecode into the unit's code region
    let code = crate::value::CodeArena::mint(unsafe { &mut *cctx.heap_ptr() });
    let mut emitter = Emitter::new(code);
    let bytecode = emitter.emit_module(&lir_module).bytecode;

    Ok(CodeUnit::new(code, bytecode))
}

/// Compile a file to functionalized HIR (for `--dump=fhir`). Returns the HIR
/// tree and the binding arena.
pub fn compile_file_to_fhir(
    source: &str,
    symbols: &mut SymbolTable,
    cctx: &mut CompileCtx,
    source_name: &str,
) -> LResult<(crate::hir::Hir, BindingArena)> {
    let f = compile_file_frontend(source, symbols, cctx, source_name, Layer::Instance)?;
    Ok((f.hir, f.arena))
}

/// [`compile_file_to_fhir`], with the types the compile inferred for that HIR.
/// A test reads a node's type here instead of running inference again, which
/// would lose the facts the graft handed the compile's own inference.
#[cfg(test)]
pub(crate) fn compile_file_to_typed_fhir(
    source: &str,
    symbols: &mut SymbolTable,
    cctx: &mut CompileCtx,
    source_name: &str,
) -> LResult<(crate::hir::Hir, BindingArena, crate::hir::TypeInfo)> {
    let f = compile_file_frontend(source, symbols, cctx, source_name, Layer::Instance)?;
    Ok((f.hir, f.arena, f.types))
}

/// All top-level forms are analyzed together, enabling mutual recursion.
/// Returns one `CodeUnit`. Primitives are pre-bound as immutable
/// Local bindings in an outer scope.
pub fn compile_file(
    source: &str,
    symbols: &mut SymbolTable,
    cctx: &mut CompileCtx,
    source_name: &str,
) -> LResult<CodeUnit> {
    compile_file_inner(source, symbols, cctx, source_name, Layer::Instance).map(|file| file.unit)
}

/// Like `compile_file`, but for a REPL line: the line also sees the macros and
/// definitions earlier lines made (`CompileCtx::register_repl_macros`,
/// `CompileCtx::register_repl_binding`), and the Expander comes back so the
/// REPL can keep the macros this line defines.
pub fn compile_file_repl(
    source: &str,
    symbols: &mut SymbolTable,
    cctx: &mut CompileCtx,
    source_name: &str,
) -> LResult<(CodeUnit, crate::syntax::Expander)> {
    compile_file_inner(source, symbols, cctx, source_name, Layer::Repl)
        .map(|file| (file.unit, file.expander))
}

/// What a file's compile produced: its unit, and the expander that expanded it.
struct FileUnit {
    unit: CodeUnit,
    expander: crate::syntax::Expander,
}

fn compile_file_inner(
    source: &str,
    symbols: &mut SymbolTable,
    cctx: &mut CompileCtx,
    source_name: &str,
    layer: Layer,
) -> LResult<FileUnit> {
    let ct = crate::trace::compile();
    let Frontend {
        hir,
        arena,
        expander,
        prim_values,
        types,
    } = compile_file_frontend(source, symbols, cctx, source_name, layer)?;

    // Lower to LIR
    let t = std::time::Instant::now();
    let pc = crate::lir::intrinsics::PrimitiveClassification::new(cctx.primitive_meta());
    let region_info =
        crate::hir::analyze_regions_with(&hir, &arena, pc.call_classification.clone());
    crate::phase!(ct, "compile", t, "{} regions", source_name);
    if crate::config::get().trace_bits() & crate::config::trace_bits::REGIONS != 0 {
        eprintln!(
            "[trace:regions] compile_file:\n{}",
            crate::hir::format_regions(&region_info, &arena, Some(symbols))
        );
    }
    let t = std::time::Instant::now();
    let mut lowerer = Lowerer::new(&arena)
        .with_heap(unsafe { &mut *cctx.heap_ptr() })
        .with_symbols(symbols)
        .with_primitive_classification(pc)
        .with_primitive_values(prim_values)
        .with_region_info(region_info)
        .with_type_info(types);

    let lir_module = lowerer.lower(&hir)?;
    crate::phase!(ct, "compile", t, "{} lower", source_name);

    // Emit bytecode
    let t = std::time::Instant::now();
    let signal = lir_module.entry.view().signal();
    let code = crate::value::CodeArena::mint(unsafe { &mut *cctx.heap_ptr() });
    let mut emitter = Emitter::new(code);
    let mut bytecode = emitter.emit_module(&lir_module).bytecode;
    crate::phase!(ct, "compile", t, "{} emit", source_name);
    bytecode.signal = signal;

    Ok(FileUnit {
        unit: CodeUnit::new(code, bytecode),
        expander,
    })
}

/// Compile a file in the per-form fault-barrier test mode
/// (docs/test-runner.md).
///
/// The file is compiled ONCE through the whole-module `Analyzer::analyze_file`
/// path (so binding resolution, capture analysis, signal inference, and epoch
/// migration all apply across the file). The returned module, when executed,
/// evaluates the file's `def`/`var` forms eagerly. That establishes the shared
/// bindings, which each test form after them can see. It returns a mutable array of `[index thunk]` pairs, one 0-arg thunk per test
/// (expression) form, each capturing that shared environment.
///
/// The runner then runs each thunk on each tier with a fault barrier OUTSIDE the
/// tiered closure (a worker fiber + `protect`); see `src/test`.
pub fn compile_barrier_module(
    source: &str,
    symbols: &mut SymbolTable,
    cctx: &mut CompileCtx,
    source_name: &str,
) -> LResult<CodeUnit> {
    compile_module_with_transform(source, symbols, cctx, source_name, barrier_transform)
}

/// Shared body for the test compilation modes (`compile_barrier_module`,
/// `compile_whole_module`): run the file front end with `xform` applied to the
/// expanded forms, then lower and emit to bytecode. The two modes differ only in
/// the transform (per-form thunks vs one whole-file thunk).
fn compile_module_with_transform(
    source: &str,
    symbols: &mut SymbolTable,
    cctx: &mut CompileCtx,
    source_name: &str,
    xform: impl FnOnce(&SyntaxArena, Vec<Syntax>, crate::syntax::ScopeId) -> Vec<Syntax>,
) -> LResult<CodeUnit> {
    let frontend =
        compile_file_frontend_xform(source, symbols, cctx, source_name, Layer::Instance, xform)?;
    lower_frontend(frontend, symbols, cctx)
}

/// Like `compile_module_with_transform`, but from already-read top-level
/// `syntaxes`, read in one VM and compiled in another. Powers
/// `compile/whole-module-syntax`, where the runner reads a multi-form file in
/// the main VM and ships its syntax to a worker that compiles it here.
fn compile_syntaxes_with_transform(
    syntaxes: Vec<Syntax>,
    symbols: &mut SymbolTable,
    cctx: &mut CompileCtx,
    source_name: &str,
    xform: impl FnOnce(&SyntaxArena, Vec<Syntax>, crate::syntax::ScopeId) -> Vec<Syntax>,
) -> LResult<CodeUnit> {
    let frontend = compile_syntaxes_frontend_xform(syntaxes, symbols, cctx, source_name, xform)?;
    lower_frontend(frontend, symbols, cctx)
}

/// Lower + emit a front-end result to bytecode. Shared by the test modes, so
/// they differ only in how the front end is fed.
fn lower_frontend(
    frontend: Frontend,
    symbols: &SymbolTable,
    cctx: &mut CompileCtx,
) -> LResult<CodeUnit> {
    let Frontend {
        hir,
        arena,
        prim_values,
        types,
        ..
    } = frontend;

    let pc = crate::lir::intrinsics::PrimitiveClassification::new(cctx.primitive_meta());
    let region_info =
        crate::hir::analyze_regions_with(&hir, &arena, pc.call_classification.clone());
    let mut lowerer = Lowerer::new(&arena)
        .with_heap(unsafe { &mut *cctx.heap_ptr() })
        .with_symbols(symbols)
        .with_primitive_classification(pc)
        .with_primitive_values(prim_values)
        .with_region_info(region_info)
        .with_type_info(types);
    let lir_module = lowerer.lower(&hir)?;

    let signal = lir_module.entry.view().signal();
    let code = crate::value::CodeArena::mint(unsafe { &mut *cctx.heap_ptr() });
    let mut emitter = Emitter::new(code);
    let mut bytecode = emitter.emit_module(&lir_module).bytecode;
    bytecode.signal = signal;

    Ok(CodeUnit::new(code, bytecode))
}

#[cfg(test)]
mod tests;
