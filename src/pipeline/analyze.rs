// audited: 2026-12-30
//! The entry points that analyze one form or a whole file to HIR, for the linter, the LSP and compile/analyze.
//!
//! docs/pipeline.md

use super::AnalyzeResult;
use super::CompileCtx;
use crate::error::LResult;
use crate::hir::{classify_form, Analyzer, BindingArena};
use crate::reader::{read_syntax, read_syntax_all};
use crate::symbol::SymbolTable;
use crate::syntax::{Span, UnitTag};
use crate::vm::VM;

/// Analyze one form to HIR and mark its tail calls. Nothing is regularized
/// or lowered. Tests use it; the linter and the LSP analyze whole files with
/// `analyze_file`.
pub fn analyze(
    source: &str,
    symbols: &mut SymbolTable,
    vm: &mut VM,
    cctx: &mut CompileCtx,
    source_name: &str,
) -> LResult<AnalyzeResult> {
    // One working arena per analysis, freed when the HIR is built: the result
    // carries spans, not nodes, so nothing in it points here.
    let arena = unsafe { crate::syntax::SyntaxArena::mint(&mut *cctx.heap_ptr()) };
    let out = analyze_in_arena(arena, source, symbols, vm, cctx, source_name);
    unsafe { (*cctx.heap_ptr()).decref_region_if_present(arena.region()) };
    out
}

fn analyze_in_arena(
    arena: crate::syntax::SyntaxArena,
    source: &str,
    symbols: &mut SymbolTable,
    vm: &mut VM,
    cctx: &mut CompileCtx,
    source_name: &str,
) -> LResult<AnalyzeResult> {
    let syntax = read_syntax(arena, source, source_name)?;

    let unit = UnitTag::of(source_name, std::slice::from_ref(&syntax));
    let (mut expander, meta) = cctx.expander_and_meta(vm, arena, unit)?;

    let expanded = expander.expand(syntax, symbols, vm)?;
    let expansion = expander.take_findings();
    let mut arena = BindingArena::new();
    let mut analyzer = Analyzer::new_with_primitives(
        symbols,
        &mut arena,
        meta.signals.clone(),
        meta.arities.clone(),
    );
    analyzer.bind_primitives(&meta);
    analyzer.set_macro_calls(expander.take_macro_calls());
    analyzer.record_written();
    let analysis = analyzer.analyze(&expanded)?;
    let errors = analysis.errors;
    let lambda_decls = analyzer.take_lambda_decls();
    let top_direct = analyzer.take_top_direct();
    let fixed = analyzer.fixed_signals();
    let written = analyzer.take_written();
    drop(analyzer);
    let mut hir = analysis.hir;
    crate::hir::tailcall::mark_tail_calls(&mut hir);
    Ok(AnalyzeResult {
        hir,
        arena,
        errors,
        lambda_decls,
        top_direct,
        fixed,
        written,
        expansion,
    })
}

/// Analyze a file as one letrec to HIR and mark its tail calls. Nothing is
/// regularized or lowered.
///
/// The LSP, the linter, `compile/analyze` and the signal solver read a file
/// this way. The analysis compiles no other file, so a cycle of imports does
/// not recurse.
pub fn analyze_file(
    source: &str,
    symbols: &mut SymbolTable,
    vm: &mut VM,
    cctx: &mut CompileCtx,
    source_name: &str,
) -> LResult<AnalyzeResult> {
    let arena = unsafe { crate::syntax::SyntaxArena::mint(&mut *cctx.heap_ptr()) };
    let out = analyze_file_in_arena(arena, source, symbols, vm, cctx, source_name);
    unsafe { (*cctx.heap_ptr()).decref_region_if_present(arena.region()) };
    out
}

fn analyze_file_in_arena(
    arena: crate::syntax::SyntaxArena,
    source: &str,
    symbols: &mut SymbolTable,
    vm: &mut VM,
    cctx: &mut CompileCtx,
    source_name: &str,
) -> LResult<AnalyzeResult> {
    let mut syntaxes = read_syntax_all(arena, source, source_name)?;
    let unit = UnitTag::of(source_name, &syntaxes);

    // Strip the epoch and version declarations and migrate old-epoch syntax,
    // as the compile front end does, so the linter and the portrait read the
    // forms the compiler reads. Unlike the front end, this checks no lexicon,
    // stamps no file scope and binds no `core_env`.
    let source_epoch = crate::epoch::extract_epoch(&mut syntaxes)?;
    crate::pipeline::directives::extract_semver_directives(&mut syntaxes)?;
    if let Some(epoch) = source_epoch {
        crate::epoch::migrate_forms(&arena, &mut syntaxes, epoch)?;
    }

    let (mut expander, meta) = cctx.expander_and_meta(vm, arena, unit)?;

    // Expand all forms, splicing each include where it stands.
    let expanded_forms = expander.expand_forms(syntaxes, symbols, vm)?;
    let expansion = expander.take_findings();

    // Classify each form
    let forms = expanded_forms.iter().map(classify_form).collect();

    // Compute span
    let span = if expanded_forms.is_empty() {
        Span::synthetic()
    } else {
        expanded_forms[0]
            .span
            .merge(&expanded_forms[expanded_forms.len() - 1].span)
    };

    // Analyze
    let mut arena = BindingArena::new();
    let mut analyzer = Analyzer::new_with_primitives(
        symbols,
        &mut arena,
        meta.signals.clone(),
        meta.arities.clone(),
    );
    analyzer.bind_primitives(&meta);
    analyzer.set_macro_calls(expander.take_macro_calls());
    analyzer.record_written();
    let mut hir = analyzer.analyze_file(forms, span)?;
    let errors = analyzer.take_errors();
    let lambda_decls = analyzer.take_lambda_decls();
    let top_direct = analyzer.take_top_direct();
    let fixed = analyzer.fixed_signals();
    let written = analyzer.take_written();
    drop(analyzer);

    crate::hir::tailcall::mark_tail_calls(&mut hir);
    Ok(AnalyzeResult {
        hir,
        arena,
        errors,
        lambda_decls,
        top_direct,
        fixed,
        written,
        expansion,
    })
}
