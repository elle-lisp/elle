// audited: 2026-12-03
//! When a macro and its compiled transformer are freed: with the last handle that holds the macro's region.
//!
//! src/syntax/expand/overview.md
//! docs/macros/values.md

use super::ownership::{mid_run_discriminator, mid_run_growth};
use super::*;
use crate::pipeline::{compile_file, eval_all, CompileCtx};
use crate::symbol::SymbolTable;
use crate::value::SymbolId;
use crate::vm::VM;

/// An eval that defines `m` and expands it once: its compile fills the new
/// macro's slot, and the macro before it drops.
const REDEFINE_AND_USE: &str = "(eval '(begin (defmacro m [x] x) (m 1)))";

/// The control: the same definition, never expanded, so no transformer is
/// ever compiled. Whatever else an eval costs, this costs too.
const REDEFINE_ONLY: &str = "(eval '(begin (defmacro m [x] x) 1))";

/// The growth of `gauge` over 200 runs of `body`, on a runtime with no stdlib.
fn growth(body: &str, gauge: &str) -> i64 {
    mid_run_growth(Runtime::without_stdlib(), "", body, gauge)
}

// The VM's `eval` expander lives as long as the VM, so a redefinition through
// `eval` is the one way its old definition goes. Each run of the subject
// replaces a definition whose transformer it compiled on the run before.
//
// The counter-factual is a macro that never frees: every replaced macro
// strands its transformer's region, and the subject grows by at least one
// region and one object per run over the control.
#[test]
fn a_redefined_macro_frees_the_transformer_it_replaces() {
    for gauge in ["arena/region-count", "arena/count"] {
        let live = mid_run_discriminator(Runtime::without_stdlib(), gauge);
        assert!(
            live >= 150,
            "{gauge} reads {live} for a shape that retains every run"
        );
        let subject = growth(REDEFINE_AND_USE, gauge);
        let control = growth(REDEFINE_ONLY, gauge);
        assert!(
            subject - control < 20,
            "{gauge}: 200 redefinitions grew {subject} with each transformer used and {control} \
             with none compiled"
        );
    }
}

/// The growth of the instance heap's regions and objects over `n` compiles of
/// `src`, after `warm` compiles that fill whatever a first compile fills.
fn compile_growth(src: &str, warm: usize, n: usize) -> (i64, i64) {
    let mut rt = Runtime::without_stdlib();
    let compile = |rt: &mut Runtime| {
        let (_vm, symbols, cctx) = rt.parts();
        compile_file(src, symbols, cctx, "<macros>").expect("compiles");
    };
    for _ in 0..warm {
        compile(&mut rt);
    }
    let regions = rt.heap().active_region_count() as i64;
    let objects = rt.heap().visible_len() as i64;
    for _ in 0..n {
        compile(&mut rt);
    }
    (
        rt.heap().active_region_count() as i64 - regions,
        rt.heap().visible_len() as i64 - objects,
    )
}

// A macro a unit defines lives in the unit's clone of the instance expander
// alone, so the macro drops when the compile returns.
//
// The counter-factual is the same macro that never frees: each compile
// strands the transformer it compiled for the unit's own use of the macro.
#[test]
fn a_macro_a_unit_defines_is_freed_with_the_unit() {
    let (regions, objects) = compile_growth("(defmacro m [x] x) (m 1)", 5, 100);
    let (control_regions, control_objects) = compile_growth("(defmacro m [x] x) 1", 5, 100);
    assert!(
        regions - control_regions < 10,
        "100 compiles that each expand their own macro grew {regions} regions, \
         against {control_regions} for a macro never expanded"
    );
    assert!(
        objects - control_objects < 10,
        "100 compiles that each expand their own macro grew {objects} objects, \
         against {control_objects} for a macro never expanded"
    );
}

/// The regions a runtime with no stdlib leaves after running `src` and
/// tearing down.
fn residue_after(src: &str) -> usize {
    let mut rt = Runtime::without_stdlib();
    {
        let (vm, symbols, cctx) = rt.parts();
        eval_all(src, symbols, vm, cctx, "<macros>").expect("runs");
    }
    rt.teardown().live_regions
}

// The `eval` expander still holds `m` at teardown, with its transformer
// compiled. Teardown must free it before it counts what is left.
//
// The counter-factual is a teardown that drops the compile context's handles
// alone: the `eval` expander drops with the VM, after the count, and the
// subject leaves its transformer's region behind where the control leaves
// none.
#[test]
fn teardown_frees_the_transformers_the_eval_expander_holds() {
    assert_eq!(
        residue_after(REDEFINE_AND_USE),
        residue_after(REDEFINE_ONLY),
        "a macro defined and expanded through eval leaves more behind at teardown \
         than one defined and never expanded"
    );
}

// `eval` expands on the caller's VM, which shares the compile context's heap
// (docs/pipeline.md). So a transformer that expansion compiles lives on the
// heap of its macro, and the context's release frees it there.
//
// The counter-factual is a release that keeps the macro an `eval` filled: the
// transformer's region outlives the release, and the teardown sweep meets it.
#[test]
fn a_release_frees_the_transformer_an_eval_compiled() {
    let mut symbols = SymbolTable::new();
    let mut cctx = CompileCtx::new(&mut symbols);
    let mut vm = VM::new_with_heap(cctx.heap_ptr());
    crate::register_primitives(&mut vm, &mut symbols);
    assert!(
        cctx.macros()[&SymbolId::of("when")].transformer().is_none(),
        "the prelude compiles no transformer, so the eval below compiles `when`'s"
    );

    crate::pipeline::eval(
        "(when true 1)",
        &mut symbols,
        &mut vm,
        &mut cctx,
        "<macros>",
    )
    .expect("evaluates");
    let transformer = cctx.macros()[&SymbolId::of("when")]
        .transformer()
        .expect("the eval filled the compile context's slot");
    assert!(
        vm.heap().owning_region_of(transformer).is_some(),
        "the transformer lives on the heap the caller and the context share"
    );

    let regions = vm.heap().active_region_count();
    let over_frees = vm.heap().over_frees();
    cctx.release();
    assert!(
        vm.heap().active_region_count() < regions,
        "the release left the transformer's region behind"
    );
    assert_eq!(vm.heap().over_frees(), over_frees, "a release ran twice");
}

// A transformer that runs `eval` compiles the inner macro's transformer while
// the outer expansion's allocation scope is open, and that scope's reclaim
// balances every reference no recorded edge explains. A handle's reference to
// the inner macro is held from Rust. The nested `eval` builds an expander of
// its own, which the outer one replaces on the VM, so the inner macro's handle
// drops after the reclaim has run.
//
// The trap is a reclaim that counts the handle's reference as scratch: it
// frees the inner macro, and the handle's drop then decrefs a freed region.
// A debug build stops on that over-free; a release build counts it.
#[test]
fn a_transformer_compiled_inside_another_expansion_is_released_once() {
    let mut rt = Runtime::without_stdlib();
    let over_frees = rt.heap().over_frees();
    {
        let (vm, symbols, cctx) = rt.parts();
        let value = eval_all(
            "(eval '(begin \
               (defmacro outer [] \
                 (begin (eval '(begin (defmacro inner [x] x) (inner 1))) 42)) \
               (outer)))",
            symbols,
            vm,
            cctx,
            "<macros>",
        )
        .expect("runs");
        assert_eq!(value.as_int(), Some(42));
    }
    assert_eq!(rt.heap().over_frees(), over_frees, "a release ran twice");
    assert_eq!(
        rt.teardown().live_regions,
        0,
        "a transformer compiled inside another expansion outlived teardown"
    );
}

// A release drops the master expander's handles, so every macro the prelude
// defined frees before the sweep. The counter-factual is a release that
// empties each slot alone: every macro's region outlives it.
#[test]
fn a_release_frees_every_macro_the_context_holds() {
    let mut cctx = CompileCtx::new(&mut SymbolTable::new());
    let mut vm = VM::new_with_heap(cctx.heap_ptr());
    let regions: Vec<_> = cctx
        .macros()
        .values()
        .map(|def| crate::value::arena::region_of(vm.heap(), def.value()).expect("a region"))
        .collect();
    assert!(!regions.is_empty(), "the prelude defined no macro");

    cctx.release();
    for region in regions {
        assert_eq!(
            crate::value::arena::region_rc(vm.heap(), region),
            0,
            "a macro outlived the release of the context that held it"
        );
    }
}
