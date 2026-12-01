// audited: 2026-12-01
//! The macros a boot image carries: each a macro value, in name order, with its filled transformer beside it.
//!
//! docs/impl/image/boot.md
//! docs/macros/values.md

use std::collections::BTreeSet;

use crate::pipeline::eval_all;
use crate::runtime::Runtime;
use crate::symbol::SymbolTable;
use crate::value::arena::region_of;
use crate::value::fiberheap::FiberHeap;
use crate::value::SymbolId;

use super::{boot_scratch, image, BootSource};

/// Each macro this instance holds, with whether its transformer cache is
/// filled. The pair is the whole of what the image has to carry. A name with no
/// entry is a macro the hydrated instance cannot expand. A filled cache that
/// arrives empty is a transformer compiled in some later expansion context
/// instead of the real one.
fn macro_shape(rt: &mut Runtime) -> BTreeSet<(String, bool)> {
    rt.compile()
        .macros()
        .values()
        .map(|def| (def.name.clone(), def.transformer().is_some()))
        .collect()
}

// docs/impl/image/sealing.md: the filled caches hydrate without recompiling,
// and a cache the boot never filled stays empty and fills lazily as today. So
// the table an image boot installs carries the same names with the same split
// as the source boot it was dumped from.
//
// The counter-factual is a dump that drops the caches. Every name still
// arrives and every macro still expands. But each one silently recompiles its
// transformer in the first expansion context that asks, which is the
// mis-scoping the lazy fill exists to avoid.
#[test]
fn the_macro_table_crosses_with_its_filled_transformers() {
    let scratch = boot_scratch("macros");
    let mut source = Runtime::with_boot_image(image(&scratch));
    assert_eq!(source.boot_source(), BootSource::Compiled);
    let before = macro_shape(&mut source);
    assert!(
        before.iter().any(|(_, filled)| *filled),
        "no transformer was filled at boot, so this test exercises nothing"
    );
    assert!(
        before.iter().any(|(_, filled)| !*filled),
        "every transformer was filled at boot, so the lazy half is untested"
    );
    drop(source);

    let mut hydrated = Runtime::with_boot_image(image(&scratch));
    assert_eq!(hydrated.boot_source(), BootSource::Image);
    assert_eq!(
        macro_shape(&mut hydrated),
        before,
        "the hydrated macro table differs from the one that was dumped"
    );
}

// Each macro carries its own name, so the root holds the macros as an array
// and needs no keys. The counter-factual is a struct of entry structs, which
// a hydrating instance turns back into macros field by field.
#[test]
fn the_boot_image_carries_its_macros_as_an_array_in_name_order() {
    let scratch = boot_scratch("macro-array");
    let mut names: Vec<String> = {
        let mut source = Runtime::with_boot_image(image(&scratch));
        assert_eq!(source.boot_source(), BootSource::Compiled);
        let names = source.compile().macros().values().map(|d| d.name.clone());
        names.collect()
    };
    names.sort();
    let path = image(&scratch).path().expect("this build names its image");

    // The trap: the exports name this instance's default trait tables, which
    // hydration looks up rather than carries. A bare heap has none, so it
    // refuses the image before any macro is read.
    let mut heap = FiberHeap::new();
    crate::primitives::traitregistry::init_default_traits(&mut heap);
    let mut symbols = SymbolTable::new();
    let boot = super::super::hydrate_path(&mut heap, &mut symbols, &path).expect("hydrates");
    let carried = boot.macros.as_array().expect("the macros are an array");
    let shown: Vec<String> = carried
        .iter()
        .map(|m| m.display_with(Some(&symbols)).to_string())
        .collect();
    let expected: Vec<String> = names.iter().map(|n| format!("#<macro {n}>")).collect();
    assert_eq!(shown, expected);
}

// A macro an image carries lives in the hydrated region, and so does the
// transformer its slot holds. The counter-factual is an install that builds
// each macro afresh in a region of its own: the macro and its transformer then
// sit in two regions, and the slot holds a reference across them.
#[test]
fn a_hydrated_macro_shares_the_image_region_with_its_transformer() {
    let scratch = boot_scratch("macro-region");
    drop(Runtime::with_boot_image(image(&scratch)));
    let mut rt = Runtime::with_boot_image(image(&scratch));
    assert_eq!(rt.boot_source(), BootSource::Image);
    let filled: Vec<_> = rt
        .compile()
        .macros()
        .values()
        .filter_map(|d| Some((d.value(), d.transformer()?)))
        .collect();
    assert!(
        !filled.is_empty(),
        "no transformer crossed filled, so this test exercises nothing"
    );
    for (value, transformer) in filled {
        assert_eq!(value.type_name(), "macro");
        assert_eq!(
            region_of(rt.heap(), value),
            region_of(rt.heap(), transformer)
        );
    }
}

// docs/macros/values.md: teardown empties each macro's slot before it drops
// the handles. `try` crosses the image with its slot empty, so the program
// below compiles its transformer, and that closure calls code in the hydrated
// region that holds `try`.
//
// The counter-factual is a teardown that drops the handles alone. The slot's
// edge and the transformer's reference into the hydrated region form a cycle,
// and the sweep leaves the hydrated region, the root region and the
// transformer's region alive.
#[test]
fn a_slot_filled_after_an_image_boot_frees_at_teardown() {
    let scratch = boot_scratch("macro-teardown");
    drop(Runtime::with_boot_image(image(&scratch)));
    let mut rt = Runtime::with_boot_image(image(&scratch));
    assert_eq!(rt.boot_source(), BootSource::Image);
    let try_id = SymbolId::of("try");
    assert!(
        rt.compile().macros()[&try_id].transformer().is_none(),
        "the image carries try filled, so this test exercises nothing"
    );
    {
        let (vm, symbols, cctx) = rt.parts();
        eval_all("(try (error 1) (catch e 2))", symbols, vm, cctx, "<macros>").expect("runs");
    }
    assert!(
        rt.compile().macros()[&try_id].transformer().is_some(),
        "the program filled no slot, so this test exercises nothing"
    );
    let over_frees = rt.heap().over_frees();
    assert_eq!(
        rt.teardown().live_regions,
        0,
        "a transformer filled after an image boot outlived teardown"
    );
    assert_eq!(rt.heap().over_frees(), over_frees, "a release ran twice");
}
