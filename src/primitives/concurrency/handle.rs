// audited: 2026-11-29
//! What a thread handle answers: `sys/thread-state`, the state a join reads, and `sys/kill`.
//!
//! docs/threads.md
//! docs/impl/send/spawn.md

use crate::image::{Attached, Parcel};
use crate::primitives::chan::receiver_value;
use crate::primitives::ctx::NativeCtx;
use crate::primitives::def::RegionEffect;
use crate::signals::Signal;
use crate::symbol::SymbolTable;
use crate::value::fiber::{SignalBits, SIG_ERROR, SIG_OK};
use crate::value::heap::WorkerOutcome;
use crate::value::types::Arity;
use crate::value::Value;
use std::sync::Arc;

/// Non-blocking inspection of a thread handle — a single check, never a
/// loop. The building block for the scheduler-cooperative `sys/join`
/// (defined in stdlib).
/// (sys/thread-state thread-handle)
///
/// Returns one of:
///   - `[:ready value]`  — the thread finished; `value` is its result. The
///     first call attaches the result's parcel to the caller's heap and
///     stores it in the handle's box, and every call answers what the box
///     holds (docs/impl/send/spawn.md).
///   - `[:failed message]` — the thread finished by erroring (or panicked).
///   - `[:unsendable message]` — the thread answered a value the move
///     policy refuses, so its result could not cross.
///   - `[:killed]` — the thread was killed (docs/threads.md).
///   - `[:pending receiver]` — the thread is still running; `receiver` is a
///     fresh `chan/receiver` over its completion channel, suitable for
///     `chan/select` (which yields to the scheduler rather than polling).
///
/// Peeking the result slot first makes a finished thread (or a repeated
/// join) return immediately without touching the channel — so `sys/join`
/// is idempotent and the common already-done case never yields.
pub(crate) fn prim_thread_state(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    if let Some(handle) = args[0].as_thread_handle() {
        if let Ok(mut holder) = handle.result.lock() {
            if let Some(WorkerOutcome::Ready(_)) = holder.as_ref() {
                let Some(WorkerOutcome::Ready(parcel)) = holder.replace(WorkerOutcome::Joined)
                else {
                    unreachable!("the slot held a ready outcome under this lock");
                };
                if let Err(e) = attach_result(ctx, handle.joined, parcel) {
                    *holder = Some(WorkerOutcome::Failed(e));
                }
            }
            if let Some(outcome) = holder.as_ref() {
                return match outcome {
                    WorkerOutcome::Ready(_) => unreachable!("a ready outcome was joined above"),
                    WorkerOutcome::Joined => {
                        let value = handle
                            .joined
                            .lbox_get()
                            .expect("a thread handle's joined field is a box");
                        (SIG_OK, ctx.array(vec![Value::keyword("ready"), value]))
                    }
                    WorkerOutcome::Failed(e) => {
                        let msg = ctx.string(e.clone());
                        (SIG_OK, ctx.array(vec![Value::keyword("failed"), msg]))
                    }
                    WorkerOutcome::Unsendable(e) => {
                        let msg = ctx.string(e.clone());
                        (SIG_OK, ctx.array(vec![Value::keyword("unsendable"), msg]))
                    }
                    WorkerOutcome::Killed => (SIG_OK, ctx.array(vec![Value::keyword("killed")])),
                };
            }
        }
        // Still running: hand back a fresh chan/receiver over the completion
        // channel so the caller can chan/select on it (yielding meanwhile).
        let rx = receiver_value(handle.done_rx.clone(), Arc::clone(&handle.done_wake), ctx);
        (SIG_OK, ctx.array(vec![Value::keyword("pending"), rx]))
    } else {
        (
            SIG_ERROR,
            ctx.error(
                "type-error",
                "thread-state: argument must be a thread handle".to_string(),
            ),
        )
    }
}

/// Attach a worker's result to the caller's heap and store it in `joined`, the
/// handle's box, which then holds the one reference the result's region keeps
/// (docs/impl/send/spawn.md). The joiner's memo learns the names the parcel
/// carries. A refusal answers the message a `Failed` outcome holds.
fn attach_result(ctx: &mut NativeCtx<'_>, joined: Value, parcel: Parcel) -> Result<(), String> {
    let mut empty = SymbolTable::new();
    // SAFETY: a non-null `symbols_ptr` names the memo of the instance that
    // runs this call, which outlives the call.
    let memo = unsafe { ctx.vm().symbols_ptr.as_mut() }.unwrap_or(&mut empty);
    let heap = ctx.heap_mut();
    let Attached { root, region } = parcel
        .attach(heap, memo)
        .map_err(|e| format!("cannot attach the result: {e}"))?;
    crate::value::arena::lbox_store_with_rebind(heap, joined, root);
    if let Some(region) = region {
        heap.decref_region(region);
    }
    Ok(())
}

/// `(sys/kill thread-handle)` — pull the worker's kill switch, which ends it
/// at its next charge site with the terminal `:killed` error
/// (docs/threads.md). A kill after the worker's end, or a second kill,
/// changes nothing. Answers nil.
pub(crate) fn prim_kill(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    if let Some(handle) = args[0].as_thread_handle() {
        handle.kill.pull();
        (SIG_OK, Value::NIL)
    } else {
        (
            SIG_ERROR,
            ctx.error(
                "type-error",
                "kill: argument must be a thread handle".to_string(),
            ),
        )
    }
}

primitive! {
    "sys/thread-state" => prim_thread_state {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Inspect a thread handle without blocking (a single check, never a loop): [:ready value], [:failed message], [:unsendable message] (the result could not be copied to this thread), [:killed], or [:pending receiver]. Building block for sys/join (which adds the scheduler-cooperative wait + timeout).",
        params: &["thread-handle"],
        category: "sys",
        example: "(sys/thread-state thread-handle)",
        aliases: &["os/thread-state"],
        effect: RegionEffect::Fresh,
    }
    "sys/kill" => prim_kill {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Kill the worker behind a thread handle: at its next charge site, each call and each backward jump, it raises the terminal error {:error :killed}, which no mask catches, and a join on it raises the same. A kill after the worker's end, or a second kill, changes nothing. Answers nil.",
        params: &["thread-handle"],
        category: "sys",
        example: "(sys/kill thread-handle)",
        aliases: &["os/kill"],
        effect: RegionEffect::Immediate,
    }
}
