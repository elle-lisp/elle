// audited: 2026-12-29
//! Creating, holding and freeing an FFI callback, and the error slot its trampoline fills.
//!
//! docs/ffi/callbacks.md
//! docs/impl/region/effects.md

use super::*;
use crate::ffi::types::{CallingConvention, Signature, TypeDesc};
use crate::value::fiber::SignalBits;
use crate::value::Closure;

fn test_closure(heap: &mut crate::value::fiberheap::FiberHeap, arity: usize) -> Rc<Closure> {
    use crate::value::types::Arity;
    let code = crate::value::CodeBuilder::new(Vec::new(), Arity::Exact(arity), Vec::new())
        .num_locals(arity)
        .num_params(arity);
    Rc::new(Closure::new(
        code.build(heap),
        crate::value::region_slice::RegionSlice::empty(),
        SignalBits::EMPTY,
    ))
}

#[test]
fn test_create_and_free_callback() {
    let mut vm = crate::vm::VM::new();
    let closure = test_closure(vm.heap(), 2);
    let sig = Signature {
        convention: CallingConvention::Default,
        ret: TypeDesc::I32,
        args: vec![TypeDesc::Ptr, TypeDesc::Ptr],
        fixed_args: None,
    };

    // NIL closure-value: these tests create/free the callback without ever
    // invoking it, so no body runs and the register handoff is unexercised.
    let cb = create_callback(closure, Value::NIL, sig, &mut vm as *mut crate::vm::VM).unwrap();
    assert_ne!(cb.code_ptr, 0);
    free_callback(cb);
}

#[test]
fn test_variadic_callback_rejected() {
    let mut vm = crate::vm::VM::new();
    let closure = test_closure(vm.heap(), 2);
    let sig = Signature {
        convention: CallingConvention::Default,
        ret: TypeDesc::I32,
        args: vec![TypeDesc::Ptr, TypeDesc::I32],
        fixed_args: Some(1),
    };

    let result = create_callback(closure, Value::NIL, sig, &mut vm as *mut crate::vm::VM);
    assert!(result.is_err());
}

#[test]
fn test_callback_store() {
    let mut vm = crate::vm::VM::new();
    let closure = test_closure(vm.heap(), 1);
    let sig = Signature {
        convention: CallingConvention::Default,
        ret: TypeDesc::Void,
        args: vec![TypeDesc::I32],
        fixed_args: None,
    };

    let mut store = CallbackStore::new();
    let cb = create_callback(closure, Value::NIL, sig, &mut vm as *mut crate::vm::VM).unwrap();
    let ptr = store.insert(cb);
    assert_ne!(ptr, 0);
    assert!(store.remove(ptr));
    assert!(!store.remove(ptr)); // Already removed
}

/// A heap value alone in a region of its own, on the VM's heap. `create_callback`
/// holds whatever value it is given, so the value need not be the closure.
fn value_in_fresh_region(vm: &mut crate::vm::VM) -> (crate::hir::region::RuntimeRegion, Value) {
    let region = vm.heap().new_runtime_region();
    let value = crate::value::build::lbox(vm.heap(), Value::NIL, region);
    (region, value)
}

/// A callback over `value`, on `vm`.
fn callback_holding(vm: &mut crate::vm::VM, value: Value) -> ActiveCallback {
    let closure = test_closure(vm.heap(), 0);
    let sig = Signature {
        convention: CallingConvention::Default,
        ret: TypeDesc::I32,
        args: vec![],
        fixed_args: None,
    };
    create_callback(closure, value, sig, vm as *mut crate::vm::VM).unwrap()
}

/// The counter-factual: a callback that copies the closure value and counts
/// nothing. The release below then frees the region, and `region_generation`
/// moves, which is the store recording that this incarnation is gone.
#[test]
fn a_callback_holds_its_closure_until_it_is_freed() {
    let mut vm = crate::vm::VM::new();
    let (region, value) = value_in_fresh_region(&mut vm);
    let born = vm.heap().region_generation(region.get());

    let cb = callback_holding(&mut vm, value);
    vm.heap().decref_region(region);
    assert_eq!(
        vm.heap().region_generation(region.get()),
        born,
        "the callback must outlast its maker's release"
    );

    free_callback(cb);
    assert_ne!(
        vm.heap().region_generation(region.get()),
        born,
        "freeing the callback must let the closure go"
    );
}

/// The trap: a retain on an `Owned` region holds nothing, because its owner's
/// subtree drop frees it whatever its count. The counter-factual retains the
/// closure's own region, and the owner's release below frees the closure.
#[test]
fn an_owned_closure_is_held_through_its_reclamation_root() {
    let mut vm = crate::vm::VM::new();
    let (member, value) = value_in_fresh_region(&mut vm);
    let owner = vm.heap().new_runtime_region();
    vm.heap().adopt_region(owner, member);
    let born = vm.heap().region_generation(member.get());

    let cb = callback_holding(&mut vm, value);
    vm.heap().decref_region(owner);
    assert_eq!(
        vm.heap().region_generation(member.get()),
        born,
        "the closure's owner was released under a live callback"
    );

    free_callback(cb);
    assert_ne!(
        vm.heap().region_generation(member.get()),
        born,
        "freeing the callback must let the subtree go"
    );
}

/// The callback error slot lives on the VM's FFI subsystem (set by the
/// trampoline, drained by `ffi/call`): set then take yields the value once, and
/// the slot is empty before and after.
#[test]
fn test_callback_error_flag() {
    let mut vm = crate::vm::VM::new();
    assert!(vm.ffi_mut().take_callback_error().is_none());
    let region = vm.heap().new_runtime_region();
    let err = crate::value::error_val_in(vm.heap(), "test", "test error", region);
    vm.ffi_mut().set_callback_error(err);
    assert!(vm.ffi_mut().take_callback_error().is_some());
    assert!(vm.ffi_mut().take_callback_error().is_none());
}

#[test]
fn test_zero_result_does_not_crash() {
    // Allocate a buffer and verify zero_result writes zeros
    let mut buf = [0xFFu8; 16];
    unsafe {
        zero_result(&mut *buf.as_mut_ptr().cast::<c_void>(), &TypeDesc::I32);
    }
    // First 4 bytes should be zero (i32 size)
    assert_eq!(&buf[..4], &[0, 0, 0, 0]);
}

#[test]
fn test_zero_result_void() {
    // Void has no size — zero_result should be a no-op
    let mut buf = [0xFFu8; 8];
    unsafe {
        zero_result(&mut *buf.as_mut_ptr().cast::<c_void>(), &TypeDesc::Void);
    }
    // Buffer should be unchanged
    assert_eq!(&buf, &[0xFF; 8]);
}
