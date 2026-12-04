// audited: 2026-12-03
//! `VM::call_closure`, a closure run from Rust on the current fiber, and the heap a native allocates on.
//!
//! docs/impl/vm.md

use super::*;
use crate::primitives::register_primitives;
use crate::symbol::SymbolTable;
use crate::value::Value;

fn make_vm_with_primitives() -> (VM, SymbolTable) {
    let mut symbols = SymbolTable::new();
    let mut vm = VM::new();
    register_primitives(&mut vm, &mut symbols);
    (vm, symbols)
}

/// A VM with the primitives and the prelude, and the closure `src` evaluates
/// to on it.
fn closure_of(src: &str) -> (VM, Value) {
    let (mut vm, mut symbols) = make_vm_with_primitives();
    let arena = crate::syntax::SyntaxArena::mint(vm.heap());
    let mut expander = crate::syntax::Expander::on_vm(&mut vm);
    expander.set_arena(arena);
    expander.set_eval_meta(crate::primitives::build_primitive_meta(&mut symbols));
    expander.load_prelude(&mut symbols, &mut vm).unwrap();
    let syntax = crate::reader::read_syntax(arena, src, "<test>").unwrap();
    let closure =
        crate::pipeline::eval_syntax(syntax, &mut expander, &mut symbols, &mut vm).unwrap();
    assert!(closure.as_closure().is_some(), "{src} is a closure");
    (vm, closure)
}

/// Verify that call_closure with a trivial identity closure returns the argument.
#[test]
fn test_call_closure_identity() {
    let (mut vm, closure_val) = closure_of("(fn (x) x)");
    let result = vm.call_closure(closure_val, &[Value::int(42)]).unwrap();
    assert_eq!(result, Value::int(42));
}

/// Verify that call_closure propagates errors from the closure body.
#[test]
fn test_call_closure_error_propagation() {
    crate::value::arena::with_test_region(|| {
        let (mut vm, closure_val) = closure_of(r#"(fn () (error "boom"))"#);
        let result = vm.call_closure(closure_val, &[]);
        assert!(result.is_err(), "should propagate error from closure body");
    });
}

/// A closure that suspends cannot park under `call_closure`, which answers an
/// error. Trait dispatch runs a method this way, and a method that calls a
/// primitive its fiber is denied suspends on the denial. The refused park
/// leaves no frames on the fiber. Counter-factual: the host took the signal
/// out and left the park standing, so the fiber kept the refused frames and
/// the delivery ledger kept the park's funding.
#[test]
fn a_suspension_call_closure_refuses_leaves_no_frames() {
    crate::value::arena::with_test_region(|| {
        let (mut vm, closure_val) = closure_of("(fn () (yield 1) 2)");
        let result = vm.call_closure(closure_val, &[]);
        assert!(result.is_err(), "a suspension is refused with an error");
        assert!(
            vm.fiber.suspended.is_none(),
            "the refused frames leave the fiber"
        );
        assert!(
            !vm.fiber.delivery.resume_unfunded(),
            "and so does the refused park's funding"
        );
    });
}

/// Verify that `vm.heap()` and `vm.heap_ptr` name the same heap instance
/// (pointer equality). The VM owns exactly one heap, reached via `vm.heap_ptr`,
/// so the heap a test reaches via the VM is `vm.heap_ptr`.
#[test]
fn test_vm_heap_is_tls_heap() {
    let mut vm = VM::new();
    let heap_ptr = vm.heap_ptr;
    let via_accessor: *const crate::value::fiberheap::FiberHeap = vm.heap() as *const _;
    assert_eq!(
        heap_ptr as usize, via_accessor as usize,
        "vm.heap() and vm.heap_ptr must name the same instance"
    );
}

/// Verify that a value allocated through a NativeCtx is visible on `vm.heap`'s
/// region store.
#[test]
fn test_native_alloc_visible_on_vm_heap() {
    let mut vm = VM::new();
    // Allocate a string through a ctx over a real runtime region minted from
    // the heap's pool (the native-call allocation discipline).
    let region = vm.heap().new_runtime_region();
    let val = {
        let ctx = crate::primitives::ctx::Alloc::with_region(region, unsafe { &mut *vm.heap_ptr });
        ctx.string("hello from native")
    };
    assert!(
        vm.heap().owning_region_of(val).is_some(),
        "NativeFn-allocated value must be visible on vm.heap"
    );
    vm.heap().decref_region_if_present(region);
}

/// Counterfactual: verify the identity test assertion fires if we break it.
#[test]
#[ignore = "counterfactual — run manually to verify assertion strength"]
fn test_call_closure_counterfactual() {
    let (mut vm, closure_val) = closure_of("(fn (x) x)");
    let result = vm.call_closure(closure_val, &[Value::int(42)]).unwrap();
    // This should fail — intentionally wrong:
    assert_eq!(result, Value::int(99), "counterfactual: should fail here");
}
