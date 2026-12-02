// audited: 2026-12-02
//! The variable opcodes: local stores, the self-reference, and the upvalue loads and stores.
//!
//! docs/impl/vm.md

use super::core::VM;
use crate::value::Value;

#[cfg(test)]
mod tests;

/// Store the operand on top into local `idx` of the running frame, and push
/// it back. The entry block reserves every local before the body runs, so the
/// slot lies inside the stack. A slot past the stack's end means an operand
/// pop fell into the locals, which only an emitter fault does, so the store
/// panics as `LoadLocal` does.
pub(crate) fn handle_store_local(vm: &mut VM, bytecode: &[u8], ip: &mut usize) {
    let idx = vm.read_u16(bytecode, ip) as usize;
    let value = vm
        .fiber
        .stack
        .pop()
        .expect("VM bug: Stack underflow on StoreLocal");
    let frame_base = vm.current_frame_base();
    let abs_idx = frame_base + idx;
    if abs_idx >= vm.fiber.stack.len() {
        panic!(
            "VM bug: StoreLocal index out of bounds: {} (frame_base={}, idx={}, stack_len={})",
            abs_idx,
            frame_base,
            idx,
            vm.fiber.stack.len()
        );
    }
    vm.fiber.stack[abs_idx] = value;
    vm.fiber.stack.push(value);
}

/// Push the currently-executing closure — the value path for a self-reference.
/// `current_closure` is a per-activation register naming the closure whose body
/// is running (restored across every call/tail-call/suspend boundary), so a
/// value-position `loop`/`go` resolves to the closure itself with no capture
/// slot. It is a borrow (no incref): the executing closure is kept alive by the
/// activation running it. Any escape of the pushed value is counted by the
/// ordinary return/store RC path, which is RC-identical to naming the closure
/// through a binding slot, without any per-call cell.
pub(crate) fn handle_load_self(vm: &mut VM) {
    // LoadSelf is emitted only inside a closure body, and every entrant that
    // runs a closure body hands the callee through the one-shot entry register
    // (docs/impl/vm.md). So an untracked (NIL) register here means an entry path
    // dropped the handoff, and the self-reference would silently resolve to
    // nil. Fail loudly at the read.
    debug_assert!(
        !vm.fiber.current_closure.is_nil(),
        "LoadSelf on an untracked activation: an entry path ran a closure body \
         without handing the callee through `pending_entry_closure` \
         (docs/impl/vm.md)"
    );
    vm.fiber.stack.push(vm.fiber.current_closure);
}

pub(crate) fn handle_load_upvalue(
    vm: &mut VM,
    bytecode: &[u8],
    ip: &mut usize,
    closure_env: Option<&std::rc::Rc<Vec<Value>>>,
) {
    let _depth = vm.read_u8(bytecode, ip);
    let idx = vm.read_u16(bytecode, ip) as usize;

    // Load from closure environment
    let env = closure_env.expect("VM bug: LoadUpvalue used outside of closure");
    if idx >= env.len() {
        panic!(
            "VM bug: Upvalue index {} out of bounds (env size: {})",
            idx,
            env.len()
        );
    }
    let val = env[idx];
    // A capture cell, the compiler's cell for a mutable capture, unwraps. A user
    // box, a symbol and every other value push as they are.
    if val.is_capture_cell() {
        if let Some(inner) = val.capture_cell_get() {
            vm.fiber.stack.push(inner);
        }
    } else {
        // A symbol in the environment is a literal symbol value, not a variable
        // reference.
        vm.fiber.stack.push(val);
    }
}

pub(crate) fn handle_load_upvalue_raw(
    vm: &mut VM,
    bytecode: &[u8],
    ip: &mut usize,
    closure_env: Option<&std::rc::Rc<Vec<Value>>>,
) {
    let _depth = vm.read_u8(bytecode, ip);
    let idx = vm.read_u16(bytecode, ip) as usize;

    // Load from closure environment WITHOUT unwrapping cells
    // This is used when forwarding captures to nested closures
    let env = closure_env.expect("VM bug: LoadUpvalueRaw used outside of closure");
    if idx >= env.len() {
        panic!(
            "VM bug: Upvalue index {} out of bounds (env size: {})",
            idx,
            env.len()
        );
    }
    vm.fiber.stack.push(env[idx]);
}

pub(crate) fn handle_store_upvalue(
    vm: &mut VM,
    bytecode: &[u8],
    ip: &mut usize,
    closure_env: Option<&std::rc::Rc<Vec<Value>>>,
) {
    let _depth = vm.read_u8(bytecode, ip);
    let idx = vm.read_u16(bytecode, ip) as usize;
    let val = vm
        .fiber
        .stack
        .pop()
        .expect("VM bug: Stack underflow on StoreUpvalue");

    // Store to closure environment
    let env = closure_env.expect("VM bug: StoreUpvalue used outside of closure");
    if idx >= env.len() {
        panic!(
            "VM bug: Upvalue index {} out of bounds (env size: {})",
            idx,
            env.len()
        );
    }
    // A mutated upvalue is always a capture cell, shared by every closure that
    // captures the binding.
    let env_val = env[idx];
    if env_val.is_capture_cell() {
        // The funnel tracks cross-region refs relative to the cell's region.
        crate::value::arena::capture_store_with_rebind(unsafe { &mut *vm.heap_ptr }, env_val, val);
        vm.fiber.stack.push(val);
    } else {
        panic!(
            "VM bug: Cannot mutate non-capture closure environment variables (idx={}, env_len={}, val_type={}, env_val_type={})",
            idx, env.len(), val.type_name(), env_val.type_name(),
        );
    }
}
