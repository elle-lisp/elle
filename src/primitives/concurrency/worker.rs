// audited: 2026-11-29
//! The `sys/spawn` worker: stack sizing, the fresh VM it stands up, the parcels it receives and answers, and its completion channel.
//!
//! docs/threads.md
//! docs/impl/send/spawn.md

use crate::error::{LError, LResult};
use crate::image::{Attached, ImageError, Parcel};
use crate::primitives::chan::{SendableValue, WakeList};
use crate::primitives::ctx::NativeCtx;
use crate::symbol::SymbolTable;
use crate::value::fiber::{KillSwitch, SignalBits};
use crate::value::heap::{OutcomeSlot, ThreadHandle, WorkerOutcome};
use crate::value::Value;
use crate::vm::VM;
use std::sync::{Arc, Mutex};

/// Never give a worker less than this — below Rust's own default invites
/// overflow in the runtime itself.
const WORKER_STACK_FLOOR: usize = 2 * 1024 * 1024;
/// Used when the main thread's stack limit is unreadable or unbounded.
const WORKER_STACK_FALLBACK: usize = 8 * 1024 * 1024;
/// Don't reserve a pathologically large stack per worker (for example when the main
/// thread's limit is enormous). 64 MiB dwarfs any real compile depth.
const WORKER_STACK_CAP: usize = 64 * 1024 * 1024;

/// Pure policy for the worker stack size, factored out for testing: the
/// resolution order docs/threads.md states, clamped to `[FLOOR, CAP]`.
fn resolve_worker_stack(env_min_stack: Option<&str>, main_stack: Option<u64>) -> usize {
    if let Some(n) = env_min_stack.and_then(|s| s.trim().parse::<usize>().ok()) {
        return n.clamp(WORKER_STACK_FLOOR, WORKER_STACK_CAP);
    }
    match main_stack {
        // A value too large for usize is pathological — treat as the cap.
        Some(n) => usize::try_from(n)
            .unwrap_or(WORKER_STACK_CAP)
            .clamp(WORKER_STACK_FLOOR, WORKER_STACK_CAP),
        None => WORKER_STACK_FALLBACK,
    }
}

/// The main thread's stack soft limit (`RLIMIT_STACK`), or `None` if it is
/// unreadable, unset, or unbounded (`RLIM_INFINITY`) — cases the caller maps to
/// a fixed fallback rather than trying to reserve an unbounded stack.
fn main_thread_stack_limit() -> Option<u64> {
    // SAFETY: `getrlimit` reads a kernel limit into an out-param we own.
    let mut rl = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    if unsafe { libc::getrlimit(libc::RLIMIT_STACK, &mut rl) } != 0 {
        return None;
    }
    if rl.rlim_cur == libc::RLIM_INFINITY || rl.rlim_cur == 0 {
        return None;
    }
    // `rlim_t` is u64 on Linux but its width is platform-dependent, so the
    // widening to u64 is not universally a no-op even when clippy sees it as one
    // on this target.
    #[allow(clippy::useless_conversion)]
    Some(u64::from(rl.rlim_cur))
}

/// Stack size for a `sys/spawn` worker thread: see [`resolve_worker_stack`].
fn worker_stack_size() -> usize {
    let env = std::env::var("RUST_MIN_STACK").ok();
    resolve_worker_stack(env.as_deref(), main_thread_stack_limit())
}

/// The words a refusal names its value by: the policy's own text, or the
/// whole error when the seal failed otherwise (docs/impl/send/walk.md).
fn refusal(e: ImageError) -> String {
    match e {
        ImageError::Unsupported(what) => what,
        other => other.to_string(),
    }
}

/// Seal `closure` for a worker under the move policy. A refusal answers the
/// message of the `:send-error` the spawn raises (docs/impl/send/walk.md).
pub(super) fn seal_closure(closure: Value, ctx: &mut NativeCtx) -> Result<Parcel, String> {
    // The spawning instance's memo spells the names the parcel carries, so
    // the worker can print them. A VM that was never handed a memo spells
    // none.
    let empty = SymbolTable::new();
    // SAFETY: a non-null `symbols_ptr` names the memo of the instance that
    // runs this call, which outlives the call.
    let memo = unsafe { ctx.vm().symbols_ptr.as_ref() }.unwrap_or(&empty);
    Parcel::seal(ctx.heap_mut(), memo, closure)
        .map_err(|e| format!("spawn: cannot send {}", refusal(e)))
}

/// Spawn the closure `parcel` holds on a new thread, in a fresh VM, and answer
/// its handle.
///
/// `load_stdlib` selects the worker environment: `false` is the light
/// `sys/spawn-vm` worker (primitives and intrinsics only); `true` is the heavy
/// `sys/spawn` worker, which also holds the standard library. Either worker
/// boots as its parent did (docs/impl/image/boot.md).
pub(super) fn spawn_closure_impl(
    parcel: Parcel,
    load_stdlib: bool,
    ctx: &mut NativeCtx,
) -> LResult<Value> {
    let result_holder: OutcomeSlot = Arc::new(Mutex::new(None));
    let result_clone = result_holder.clone();
    // The kill switch: the handle keeps one end, the worker's VM reads the
    // other at every charge site (docs/threads.md).
    let kill = KillSwitch::new();
    let worker_kill = kill.clone();

    // Completion channel: the worker signals here AFTER storing its result,
    // so a joiner parked in `chan/select` over `done_rx` wakes exactly once
    // and finds the result already present (race-free) — a scheduler-cooperative
    // wait. The sentinel is an immediate integer (no heap) — trivially safe to
    // cross threads.
    let (done_tx, done_rx) = crossbeam_channel::unbounded::<SendableValue>();
    // The completion channel's wake list carries the spawning instance's trace
    // cell, so a `chan_trace` on the joiner's wake path gates on that instance.
    let done_wake = WakeList::new(ctx.heap_mut().trace_cell());
    let worker_wake = Arc::clone(&done_wake);
    // The worker inherits the spawning VM's Unicode generation: a program is
    // one set of string semantics, whichever VM computes a length.
    let unicode_generation = ctx.unicode_generation();
    // Moved into the worker thread beside the generation: the worker boots as
    // its parent did, from the image its parent holds or from the three
    // sources (docs/impl/image/boot.md).
    let parent_boot = ctx.worker_boot();
    // The worker takes the calling fiber's withheld set, as a fiber takes its
    // creator's (docs/signals/capabilities.md). The capability gate reads the
    // worker VM's root fiber, which starts with nothing withheld.
    let withheld = ctx.withheld();
    // The worker registers the primitives the host registered on this instance,
    // so code it compiles names what code compiled here names (docs/threads.md).
    let host_primitives = ctx.vm().host_primitives().to_vec();

    // Size the worker's stack to the main thread's: the worker compiles
    // arbitrary Elle, and the frontend recurses deep (docs/threads.md).
    let _handle = std::thread::Builder::new()
        .name("elle-os-spawn".into())
        .stack_size(worker_stack_size())
        .spawn(move || {
            // Mask all POSIX signals on this worker so the kernel never
            // selects it as a delivery target. Without this, a user
            // `(spawn closure)` thread inherits the main thread's signal
            // mask at spawn time, typically just the absorb-set from
            // `init_process_signals`. TERM/INT/QUIT/HUP are then unblocked
            // on it, and the kernel may pick it to run the terminate
            // sigaction handler. The handler still calls `_exit`, which
            // is correct end-state, but masking here keeps delivery on
            // the main thread where the rest of the runtime expects it
            // (REPL ^C, watcher-override semantics). Matches the
            // threadpool/JIT/stdin worker discipline.
            crate::io::sigfd::mask_all_signals_on_this_thread();

            // Run the worker body under catch_unwind so that even a panic (for
            // example an `.expect` deep in the VM) still finalizes the completion
            // channel below. Otherwise a joiner parked in chan/select would wait
            // forever for a wake that never comes.
            let unwind = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // This worker's own instance: its VM, symbol table, compile
                // context and region heap, owned here rather than leaked. The
                // result leaves as a parcel whose pages are no longer part of
                // this heap, so nothing on it is reachable after the join. A
                // leaked heap makes a program that runs workers in sequence
                // pay for every worker it ever ran (docs/threads.md). The core
                // drops its heap last, so the heap is live while the rest drops
                // against it.
                let mut core = crate::runtime::RuntimeCore::boot(
                    unicode_generation,
                    load_stdlib,
                    crate::runtime::BootFrom::Parent(parent_boot),
                )
                .core;
                let (vm, symbols, compile) = core.parts();
                // The spawner's pull lands at this VM's next charge, from the
                // body's first instruction on.
                vm.set_kill_switch(worker_kill);
                // After the boot, as `Runtime` registers them after its own.
                // The worker's VM records each, so its own workers inherit them.
                for def in host_primitives {
                    vm.register_host_primitive(symbols, compile, def);
                }

                // Arm the guardfree oracle on THIS worker's thread. `GUARD_ARMED`
                // is thread-local and gates the freed-page `mprotect(PROT_NONE)`
                // (src/value/fiberheap/freelog.rs), so a UAF oracle is only as wide
                // as the set of threads that armed it. A heavy worker armed as its
                // stdlib exports installed, after its benign init-time frees. The
                // light worker installs none and would otherwise leave its own
                // store unguarded. Arm here, for both worker kinds, before the
                // receive region attaches, so every store the runtime stands up
                // is covered (re-arming the heavy worker is a no-op).
                crate::value::fiberheap::freelog::arm_guard();

                // Coverage pin: when guardfree is requested, this worker's store
                // must be armed, or the use-after-frees of its receive region are
                // invisible to the oracle. The body's catch_unwind catches it, so
                // a missing arm surfaces as a `[:failed ...]` join, not a crash.
                debug_assert!(
                    !crate::config::get().has_trace("guardfree")
                        || crate::value::fiberheap::freelog::guard_armed(),
                    "os/spawn worker did not arm the guardfree oracle for its own \
                     store — receive-region use-after-frees would be invisible to \
                     --trace=guardfree on this thread",
                );

                let outcome = run_body(vm, symbols, parcel, withheld);
                if let Ok(mut holder) = result_clone.lock() {
                    *holder = Some(outcome);
                }
            }));

            // If the body panicked before storing a result, record a failure so
            // a joiner observes `[:failed ...]` rather than hanging.
            if let Ok(mut holder) = result_clone.lock() {
                if holder.is_none() {
                    // Surface the panic payload (an `.expect`/`panic!` message deep
                    // in the VM), so the join names the primitive that faulted.
                    let detail = match &unwind {
                        Err(p) => p
                            .downcast_ref::<&str>()
                            .map(|s| s.to_string())
                            .or_else(|| p.downcast_ref::<String>().cloned())
                            .unwrap_or_else(|| "non-string panic payload".to_string()),
                        Ok(_) => "result never stored".to_string(),
                    };
                    *holder = Some(WorkerOutcome::Failed(format!(
                        "worker thread panicked: {}",
                        detail
                    )));
                }
            }

            // Signal completion AFTER the result is stored. The sentinel lets a
            // joiner's chan/try-select pick up a ready value; wake_all() pokes the
            // joiner's parked poll fd (cross-thread eventfd write). A joiner that
            // wakes on this signal is guaranteed to find the result present.
            let _ = done_tx.try_send(SendableValue::new(Value::int(1)));
            worker_wake.wake_all();
        })
        .map_err(|e| LError::generic(format!("spawn: failed to start worker thread: {}", e)))?;

    Ok(ctx
        .thread_handle(|joined| ThreadHandle::new(result_holder, done_rx, done_wake, kill, joined)))
}

/// Attach the closure's parcel as this worker's receive region, run the
/// closure, and seal what it answers (docs/impl/send/spawn.md). The seal copies
/// whatever the result shares with the receive region, so releasing that
/// region leaves the result's parcel whole.
fn run_body(
    vm: &mut VM,
    symbols: &mut SymbolTable,
    parcel: Parcel,
    withheld: SignalBits,
) -> WorkerOutcome {
    let Attached { root, region } = match parcel.attach(vm.heap(), symbols) {
        Ok(attached) => attached,
        Err(e) => return WorkerOutcome::Failed(format!("the worker cannot attach: {e}")),
    };
    let recv_region = region.expect("a closure is a heap value, so its parcel holds a region");
    let closure = root
        .as_closure()
        .expect("the spawn sealed a closure")
        .clone();

    // Build execution environment: captured values + NIL slots for locals.
    // Use num_params directly (not derived from arity.min()) — they differ for
    // AtLeast/Range closures.
    let mut env_values: Vec<Value> = closure.env.to_vec();
    let num_locally_defined = closure
        .template
        .num_locals()
        .saturating_sub(closure.template.num_params());
    for i in 0..num_locally_defined {
        if closure.template.capture_locals_mask().is_set(i) {
            // Each captured-local cell gets its OWN fresh region, never the
            // receive region. The spawned closure's body owns these cells and
            // frees them with `DecrefCellRegion` at scope exit — which is
            // value-resolved to the cell's actual region — just as a normal
            // (non-spawned) call pairs `MakeCapture` with `DecrefCellRegion`.
            // A cell in the receive region would aim that `DecrefCellRegion` at
            // it, driving its RC to 0 mid-body, so the release below would
            // double-free a phantom region.
            // Pinned by tests/impl/region-spawn-capture-mutate.lisp.
            let cell_region = vm.heap().new_runtime_region();
            env_values.push(crate::value::build::capture_cell(
                vm.heap(),
                Value::NIL,
                crate::value::heap::CellOrigin::Runtime,
                cell_region,
            ));
        } else {
            env_values.push(Value::NIL);
        }
    }

    let env_rc = std::rc::Rc::new(env_values);
    // Bytecode execution allocates into explicit regions (allocating
    // opcodes resolve their static region slots). The body being run
    // IS a closure's, so hand it its executing-closure register via
    // the one-shot. Enter through `execute_code` with the template's
    // own `Code`, sharing its bytecode `Rc`, which the dispatch-entry
    // invariant compares by identity. A self-recursive spawned closure
    // then resolves its self-reference to the attached value.
    vm.pending_entry_closure = root;
    // Install the inherited denial for the spawned closure only. The setup
    // above, the boot and the attach, is the VM standing itself up, not the
    // sandboxed body. A worker whose `:error` is withheld could not stand up at
    // all. The worker has no parent to suspend into, so a denial here ends the
    // thread and `sys/join` reports it rather than offering the mediation a
    // fiber gets.
    vm.fiber.withheld = withheld;
    let result = vm.execute_code(closure.template.code(), Some(&env_rc));

    // A body that ended on an error after the switch was pulled was
    // killed: the kill lands at a charge site, and a raise at the
    // same instant answers the same way.
    let outcome = match result {
        Ok(val) => match Parcel::seal(vm.heap(), symbols, val) {
            Ok(parcel) => WorkerOutcome::Ready(parcel),
            Err(e) => WorkerOutcome::Unsendable(format!("cannot send the result: {}", refusal(e))),
        },
        Err(_) if vm.kill_switch().pulled() => WorkerOutcome::Killed,
        Err(e) => WorkerOutcome::Failed(e.to_string()),
    };
    vm.heap().decref_region(recv_region);
    outcome
}

#[cfg(test)]
mod tests;
