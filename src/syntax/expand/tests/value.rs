// audited: 2026-12-01
//! A `defmacro` builds a heap value of type `:macro` in the template arena, which every expander clone shares.
//!
//! docs/macros/values.md

use super::*;
use crate::value::Value;

/// Expand `src` on `expander`, answering the printed result.
fn expand(
    expander: &mut Expander,
    symbols: &mut SymbolTable,
    vm: &mut VM,
    arena: SyntaxArena,
    src: &str,
) -> String {
    let form = read_syntax(arena, src, "<test>").expect("test source parses");
    expander
        .expand(form, symbols, vm)
        .expect("test source expands")
        .to_string()
}

/// A fresh expander that has expanded `src`, with its symbol table, VM and
/// working arena.
fn defined(src: &str) -> (Expander, SymbolTable, VM, SyntaxArena) {
    let (mut expander, mut symbols, mut vm, arena) = setup();
    expand(&mut expander, &mut symbols, &mut vm, arena, src);
    (expander, symbols, vm, arena)
}

/// The macro value `expander` holds under `name`.
fn value_of(expander: &Expander, name: &str) -> Value {
    expander
        .lookup_macro(name)
        .expect("the macro is defined")
        .value()
}

const DOUBLE: &str = "(defmacro double (x) `(+ ,x ,x))";

// The counter-factual is a definition kept as a Rust struct: the table still
// expands every call, and no value of type `:macro` exists to bind a name to.
#[test]
fn a_defmacro_builds_a_value_of_type_macro() {
    crate::value::arena::with_test_region(|| {
        let (expander, ..) = defined(DOUBLE);
        assert_eq!(value_of(&expander, "double").type_name(), "macro");
    });
}

#[test]
fn a_macro_displays_as_its_name() {
    crate::value::arena::with_test_region(|| {
        let (expander, mut symbols, ..) = defined(DOUBLE);
        symbols.intern("double");
        let shown = value_of(&expander, "double")
            .display_with(Some(&symbols))
            .to_string();
        assert_eq!(shown, "#<macro double>");
    });
}

// A macro equals only itself, as a closure does. The counter-factual is an
// equality over the fields: two `defmacro` forms of one text would be one
// macro, and a redefinition would compare equal to what it replaced.
#[test]
fn a_macro_equals_itself_and_no_other_definition() {
    crate::value::arena::with_test_region(|| {
        let (mut expander, mut symbols, mut vm, arena) = setup();
        let src = "(defmacro m (x) x)";
        expand(&mut expander, &mut symbols, &mut vm, arena, src);
        let first = value_of(&expander, "m");
        assert_eq!(value_of(&expander, "m"), first);
        expand(&mut expander, &mut symbols, &mut vm, arena, src);
        let second = value_of(&expander, "m");
        assert_ne!(first, second, "two definitions of one text are two macros");
    });
}

// A clone of the expander copies the table and shares each macro, so the fill
// one clone makes serves every other. The counter-factual is a clone that
// copies each macro: every compile would compile its own transformer.
#[test]
fn every_clone_of_the_expander_holds_the_same_macro_value() {
    crate::value::arena::with_test_region(|| {
        let (expander, mut symbols, mut vm, arena) = defined(DOUBLE);
        let mut clone = expander.clone();
        expand(&mut clone, &mut symbols, &mut vm, arena, "(double 1)");
        let value = value_of(&expander, "double");
        assert_eq!(value.type_name(), "macro");
        assert_eq!(value_of(&clone, "double"), value);
        assert!(
            expander
                .lookup_macro("double")
                .unwrap()
                .transformer()
                .is_some(),
            "the clone's expansion filled the slot the original reads"
        );
    });
}

// The counter-factual is a macro built in the working arena of the unit that
// defined it: the unit's region dies with the unit, and every later unit that
// expands the macro reads freed pages.
#[test]
fn a_macro_lives_in_the_template_arena() {
    crate::value::arena::with_test_region(|| {
        let (expander, _symbols, mut vm, _arena) = defined(DOUBLE);
        let value = value_of(&expander, "double");
        assert_eq!(
            crate::value::arena::region_of(vm.heap(), value),
            Some(expander.templates.region())
        );
    });
}

#[test]
fn json_refuses_a_macro() {
    crate::value::arena::with_test_region(|| {
        let (expander, symbols, ..) = defined(DOUBLE);
        let value = value_of(&expander, "double");
        assert_eq!(value.type_name(), "macro");
        let written = crate::primitives::json::serialize_value(&value, Some(&symbols));
        assert!(written.is_err(), "JSON wrote a macro as {written:?}");
    });
}

// Teardown empties each slot before the sweep, because the transformer's
// region and the root region hold each other. The counter-factual is a release
// that empties one clone's view alone: a clone made before it still reads the
// transformer, and the sweep meets a region the slot still holds.
#[test]
fn a_release_empties_the_slot_every_clone_reads() {
    crate::value::arena::with_test_region(|| {
        let (mut expander, mut symbols, mut vm, arena) = defined(DOUBLE);
        expand(&mut expander, &mut symbols, &mut vm, arena, "(double 1)");
        let clone = expander.clone();
        expander.release_cached_transformers();
        assert!(clone
            .lookup_macro("double")
            .unwrap()
            .transformer()
            .is_none());
    });
}
