// audited: 2026-12-01
//! A source boot records each prelude macro's name in the instance's own symbol table, so the macro displays by name.
//!
//! docs/macros/values.md
//! docs/impl/symbol.md

use super::*;

// docs/macros/values.md: a compile context boots against the table of the
// instance it serves. The image boot's half is pinned where the image is
// hydrated (src/image/boot/tests/macros.rs).
//
// The counter-factual is a boot that loads the prelude against a table of its
// own: the instance's table never meets a prelude macro's name, and every
// prelude macro displays as a hash.
#[test]
fn a_source_boot_spells_every_prelude_macro_in_the_instances_table() {
    let mut core = RuntimeCore::bare();
    let (_vm, symbols, cctx) = core.parts();
    assert!(!cctx.macros().is_empty(), "the prelude defined no macro");
    let unspelled: Vec<String> = cctx
        .macros()
        .values()
        .map(|def| {
            (
                def.name.clone(),
                def.value().display_with(Some(symbols)).to_string(),
            )
        })
        .filter(|(name, shown)| *shown != format!("#<macro {name}>"))
        .map(|(_, shown)| shown)
        .collect();
    assert!(
        unspelled.is_empty(),
        "these macros display without their names: {unspelled:?}"
    );
}
