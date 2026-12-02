// audited: 2026-12-02
//! The bounds a `StoreLocal` holds: a reserved slot takes the store, a slot past the stack's end panics.
//!
//! docs/impl/vm.md

use super::*;

/// The operand of a `StoreLocal` naming local `idx`, as the emitter writes it.
fn operand(idx: u16) -> [u8; 2] {
    idx.to_be_bytes()
}

#[test]
fn a_store_into_a_reserved_slot_writes_it_and_pushes_the_value_back() {
    let mut vm = VM::new();
    vm.fiber
        .stack
        .extend([Value::NIL, Value::NIL, Value::int(7)]);
    let mut ip = 0;
    handle_store_local(&mut vm, &operand(1), &mut ip);
    assert_eq!(
        vm.fiber.stack.as_slice(),
        [Value::NIL, Value::int(7), Value::int(7)]
    );
    assert_eq!(ip, 2, "the store reads its two operand bytes");
}

// A slot past the stack's end means an operand pop fell into the frame's
// locals. Counter-factual: a store that pads the stack with nil up to the
// slot runs on, and the fault surfaces far away, at a read of a clobbered
// local.
#[test]
#[should_panic(expected = "VM bug: StoreLocal index out of bounds")]
fn a_store_past_the_stacks_end_panics() {
    let mut vm = VM::new();
    vm.fiber.stack.push(Value::int(7));
    let mut ip = 0;
    handle_store_local(&mut vm, &operand(0), &mut ip);
}
