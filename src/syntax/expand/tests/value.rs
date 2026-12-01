// audited: 2026-12-01
//! A `defmacro` builds a heap value of type `:macro` in a region of its own, which every expander clone shares.
//!
//! docs/macros/values.md

use super::*;
use crate::hir::region::RuntimeRegion;
use crate::value::Value;
use std::hash::{Hash, Hasher};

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
        let (expander, symbols, ..) = defined(DOUBLE);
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
// A macro orders by identity, as a closure does. The counter-factual is an
// order over the name: two definitions of one name would sort as one key.
#[test]
fn two_definitions_of_one_text_order_apart() {
    crate::value::arena::with_test_region(|| {
        let (mut expander, mut symbols, mut vm, arena) = setup();
        let src = "(defmacro m (x) x)";
        expand(&mut expander, &mut symbols, &mut vm, arena, src);
        // The redefinition below would free the first macro, so a handle
        // keeps it alive for the comparison.
        let held = expander.lookup_macro("m").expect("defined").clone();
        expand(&mut expander, &mut symbols, &mut vm, arena, src);
        let second = value_of(&expander, "m");
        assert_ne!(held.value().cmp(&second), std::cmp::Ordering::Equal);
    });
}

/// The hash a set or a table reads for `value`.
fn hash_of(value: Value) -> u64 {
    let mut state = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut state);
    state.finish()
}

// A macro hashes by identity, so the first expansion, which fills its slot,
// moves no key. The counter-factual is a hash over the fields: a set or a
// table keyed by a macro would lose it at the macro's first expansion.
#[test]
fn a_macros_hash_holds_across_its_slot_fill() {
    crate::value::arena::with_test_region(|| {
        let (mut expander, mut symbols, mut vm, arena) = defined(DOUBLE);
        let mac = value_of(&expander, "double");
        let before = hash_of(mac);
        expand(&mut expander, &mut symbols, &mut vm, arena, "(double 1)");
        assert!(
            expander
                .lookup_macro("double")
                .unwrap()
                .transformer()
                .is_some(),
            "the expansion filled no slot, so this test exercises nothing"
        );
        assert_eq!(hash_of(mac), before);
    });
}

// A macro equals only itself, so `with-traits` refuses one rather than build
// a second macro. The counter-factual is a clone that copies the macro: the
// copy is a macro equal to no definition.
#[test]
fn with_traits_refuses_a_macro() {
    crate::value::arena::with_test_region(|| {
        let (expander, _symbols, mut vm, _arena) = defined(DOUBLE);
        let mac = value_of(&expander, "double");
        let vm_ptr: *mut VM = &mut vm;
        let heap_ptr = vm.heap_ptr;
        let region = unsafe { (*heap_ptr).new_runtime_region() };
        let mut ctx = crate::primitives::ctx::NativeCtx::with_region_vm(
            region,
            unsafe { &mut *heap_ptr },
            vm_ptr,
        );
        let table = ctx.struct_from(std::collections::BTreeMap::new());
        let (bits, _) = crate::primitives::traits::prim_with_traits(&mut ctx, &[mac, table]);
        assert_eq!(
            bits,
            crate::value::fiber::SIG_ERROR,
            "with-traits copied a macro"
        );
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

/// The region `value` lives in on `vm`'s heap.
fn region(vm: &mut VM, value: Value) -> RuntimeRegion {
    crate::value::arena::region_of(vm.heap(), value).expect("a macro lives in a region")
}

// Two counter-factuals. A macro built in the working arena of the unit that
// defined it dies with the unit, and every later unit that expands it reads
// freed pages. A macro built in the root region never frees.
#[test]
fn each_macro_lives_in_a_region_of_its_own() {
    crate::value::arena::with_test_region(|| {
        let (mut expander, mut symbols, mut vm, arena) = defined(DOUBLE);
        expand(
            &mut expander,
            &mut symbols,
            &mut vm,
            arena,
            "(defmacro twice (x) x)",
        );
        let double = region(&mut vm, value_of(&expander, "double"));
        let twice = region(&mut vm, value_of(&expander, "twice"));
        assert_ne!(double, twice, "two macros share a region");
        assert_ne!(double, arena.region(), "a macro lives in the working arena");
        let root = crate::value::arena::root_region(vm.heap());
        assert_ne!(double, root, "a macro lives in the root region");
    });
}

// A handle takes a reference to the macro's region. The counter-factual is a
// handle that copies the value and counts nothing: a redefinition while an
// expansion holds the macro frees the template the expansion reads.
#[test]
fn a_clone_of_a_definition_holds_the_macros_region() {
    crate::value::arena::with_test_region(|| {
        let (expander, _symbols, mut vm, _arena) = defined(DOUBLE);
        let def = expander.lookup_macro("double").expect("defined").clone();
        let at = region(&mut vm, def.value());
        let held = crate::value::arena::region_rc(vm.heap(), at);
        let again = def.clone();
        assert_eq!(crate::value::arena::region_rc(vm.heap(), at), held + 1);
        drop(again);
        assert_eq!(crate::value::arena::region_rc(vm.heap(), at), held);
    });
}

// A redefinition drops the table's handle on the macro it replaces, and no
// other handle holds it. The counter-factual is the root region, which keeps
// every macro to teardown.
#[test]
fn a_redefinition_frees_the_macro_it_replaces() {
    crate::value::arena::with_test_region(|| {
        let (mut expander, mut symbols, mut vm, arena) = setup();
        let src = "(defmacro m (x) x)";
        expand(&mut expander, &mut symbols, &mut vm, arena, src);
        let first = region(&mut vm, value_of(&expander, "m"));
        expand(&mut expander, &mut symbols, &mut vm, arena, src);
        assert_eq!(crate::value::arena::region_rc(vm.heap(), first), 0);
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
