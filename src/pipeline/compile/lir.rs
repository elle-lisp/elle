// audited: 2026-12-01
//! Compile a file to frozen LIR, for the WASM backend and the dumps.
//!
//! src/pipeline/overview.md
//! docs/impl/wasm.md

use super::*;

/// A text that compiles ahead of a file, in the same letrec: the WASM
/// backend's stdlib. It reads under its own lexicon, never the file's.
#[derive(Clone, Copy)]
pub struct Prelude<'a> {
    name: &'a str,
    text: &'a str,
}

impl<'a> Prelude<'a> {
    /// The prelude `name` names, whose source is `text`.
    pub fn new(name: &'a str, text: &'a str) -> Self {
        Prelude { name, text }
    }
}

/// Compile a file to frozen LIR as a single synthetic letrec (for the dumps
/// and `compile/lir`).
pub fn compile_file_to_lir(
    source: &str,
    symbols: &mut SymbolTable,
    cctx: &mut CompileCtx,
    source_name: &str,
) -> Result<crate::lir::FrozenModule, String> {
    with_syntax_arena(cctx.heap_ptr(), |arena| {
        compile_file_to_lir_inner(arena, None, source, symbols, cctx, source_name)
    })
}

/// Compile `prelude`'s forms, then the file's, to frozen LIR as one letrec
/// (for the WASM backend). Each text reads under the lexicon its own
/// declaration selects and migrates from its own epoch (docs/impl/wasm.md).
pub fn compile_file_to_lir_with_prelude(
    prelude: Prelude<'_>,
    source: &str,
    symbols: &mut SymbolTable,
    cctx: &mut CompileCtx,
    source_name: &str,
) -> Result<crate::lir::FrozenModule, String> {
    with_syntax_arena(cctx.heap_ptr(), |arena| {
        compile_file_to_lir_inner(arena, Some(prelude), source, symbols, cctx, source_name)
    })
}

/// A text's forms as read, once its declaration is shown to have chosen
/// the lexicon that read it.
fn read_checked(arena: SyntaxArena, text: &str, name: &str) -> Result<Vec<Syntax>, String> {
    let forms = read_syntax_all_for(arena, text, name)?;
    crate::epoch::check_lexicon_agreement(&forms, text, name)?;
    Ok(forms)
}

/// Strip a text's declarations from `forms` and migrate them from the epoch
/// it declared. Answers that epoch.
fn strip_and_migrate(arena: SyntaxArena, forms: &mut Vec<Syntax>) -> Result<Option<u64>, String> {
    let epoch = crate::epoch::extract_epoch(forms)?;
    crate::pipeline::directives::extract_semver_directives(forms)?;
    if let Some(epoch) = epoch {
        crate::epoch::migrate_forms(&arena, forms, epoch)?;
    }
    Ok(epoch)
}

/// Read, expand and analyze a prelude and a file as one letrec, then lower it.
fn compile_file_to_lir_inner(
    arena: SyntaxArena,
    prelude: Option<Prelude<'_>>,
    source: &str,
    symbols: &mut SymbolTable,
    cctx: &mut CompileCtx,
    source_name: &str,
) -> Result<crate::lir::FrozenModule, String> {
    let mut syntaxes = Vec::new();
    if let Some(prelude) = prelude {
        syntaxes = read_checked(arena, prelude.text, prelude.name)?;
        strip_and_migrate(arena, &mut syntaxes)?;
    }
    let mut own = read_checked(arena, source, source_name)?;
    let unit = UnitTag::of(source_name, &own);
    let source_epoch = strip_and_migrate(arena, &mut own)?;
    syntaxes.append(&mut own);

    // Expand all forms, splicing each include where it stands.
    let (expanded_forms, meta, core_env) = cctx.with_macro_expansion(
        arena,
        Layer::Instance,
        unit,
        |macro_vm, mut expander, meta| {
            let expanded_forms = expander.expand_forms(syntaxes, symbols, macro_vm)?;
            Ok::<_, String>((expanded_forms, meta, expander.core_env.clone()))
        },
    )?;

    let forms: Vec<FileForm> = expanded_forms.iter().map(classify_form).collect();

    let span = if expanded_forms.is_empty() {
        Span::synthetic()
    } else {
        expanded_forms[0]
            .span
            .merge(&expanded_forms[expanded_forms.len() - 1].span)
    };

    let mut arena = BindingArena::new();
    let mut analyzer = Analyzer::new_with_primitives(
        symbols,
        &mut arena,
        meta.signals.clone(),
        meta.arities.clone(),
    );
    let effective_epoch = source_epoch.unwrap_or(crate::epoch::CURRENT_EPOCH);
    analyzer.set_immutable_by_default(effective_epoch >= 8);
    analyzer.set_unicode_generation(cctx.unicode_generation());
    analyzer.bind_primitives(&meta);
    if !core_env.is_empty() {
        analyzer.bind_compile_time_env(&core_env, true);
    }
    let mut hir = analyzer.analyze_file(forms, span)?;
    let prim_values = analyzer.primitive_values().clone();
    let errors = analyzer.take_errors();
    drop(analyzer);

    // If analysis collected undefined names, report the first one as
    // "file:line:col: message".
    // Without this, the poison nodes those errors left reach the lowerer and
    // report the opaque "internal: error poison node in lowerer".
    if !errors.is_empty() {
        let err = &errors[0];
        let msg = match &err.location {
            Some(loc) => format!(
                "{}:{}:{}: {}",
                loc.file,
                loc.line,
                loc.col,
                err.description()
            ),
            None => err.description(),
        };
        return Err(msg);
    }

    let types = crate::hir::regularize(&mut hir, &mut arena, symbols, &prim_values, cctx.graft())?;

    let pc = crate::lir::intrinsics::PrimitiveClassification::new(cctx.primitive_meta());
    let region_info =
        crate::hir::analyze_regions_with(&hir, &arena, pc.call_classification.clone());
    if crate::config::get().trace_bits() & crate::config::trace_bits::REGIONS != 0 {
        eprintln!(
            "[trace:regions] compile_file_to_lir:\n{}",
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
    lowerer.lower(&hir)
}
