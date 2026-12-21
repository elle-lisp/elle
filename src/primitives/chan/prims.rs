// audited: 2026-12-20
//! The channel primitives: make a channel, send, receive, clone and close; the select pair lives in `select`.
//!
//! docs/threads.md
//! docs/impl/region/effects.md
//! docs/impl/send/channels.md

use super::*;
use crate::primitives::ctx::NativeCtx;

/// Retain the message's region as it enters the channel buffer — the send half
/// of the genuinely-Shared (class 7) message's incoming-count accounting
/// (docs/impl/region/adopt.md).
///
/// `chan/send` is `RegionEffect::Sends` (docs/impl/region/effects.md):
/// the message crosses the fiber frontier, so it can never be Owned and stays on
/// the per-region RC path. The buffer is external to the region system, and no
/// free-time cascade balances a reference held by it. So the seam counts its
/// own reference here, the way every other fiber-frontier seam does
/// (`EscapeSite::ChanSend`; "a store into a Shared region bumps its count").
///
/// This cannot be a compile-time edge. An edge's incref is keyed on a region
/// pair the solver must name. At a real call site the channel is typically an
/// upvalue or module-level binding, so no pair exists and no incref would be
/// emitted. The message would then ride the buffer on the sender's own
/// references and be freed before the receive
/// (tests/impl/region-chan-send-owned-param-uaf.lisp). Call this only after a
/// successful enqueue; a `[:full]`/`[:disconnected]` send stores nothing.
///
/// Only a message that rides as the value itself takes it. A parcel's pages
/// have left this heap (docs/impl/send/channels.md), and an immediate message
/// has no region and no-ops.
fn retain_sent_message(ctx: &mut NativeCtx, msg: Value) {
    let heap = ctx.heap_mut();
    let region = crate::value::arena::region_of(heap, msg);
    crate::value::arena::incref_for_escape(heap, region, crate::value::arena::EscapeSite::ChanSend);
}

/// Lower the incoming count the send bumped, now that this message has left the
/// channel buffer — the receive half of the genuinely-Shared (class 7) message's
/// incoming-count accounting, balancing `retain_sent_message`. A receive removes
/// the message from the buffer, so its region's incoming count must drop by one
/// — the matching "an overwrite/drop lowers it". Call this once per message
/// pulled from the buffer, AFTER the `[:ok msg]`/`[i msg]` result carrying it is
/// built. That result's own reference then holds the message across the
/// release; releasing first could free it under the read.
///
/// A message that rides as the value itself lies in this store, because it
/// never leaves its home thread (docs/impl/send/channels.md). An immediate
/// message has no region and no-ops.
pub(super) fn release_received_message(ctx: &mut NativeCtx, msg: Value) {
    let heap = ctx.heap_mut();
    let region = crate::value::arena::region_of(heap, msg);
    crate::value::arena::decref_region(heap, region);
}

/// Helper: extract `&ChanSender` from a Value or return a type error.
pub(super) fn extract_sender<'a>(
    value: &'a Value,
    prim_name: &str,
    ctx: &mut NativeCtx,
) -> Result<&'a ChanSender, (SignalBits, Value)> {
    value.as_external::<ChanSender>().ok_or_else(|| {
        (
            SIG_ERROR,
            ctx.error(
                "type-error",
                format!(
                    "{}: expected chan/sender, got {}",
                    prim_name,
                    value.external_type_name().unwrap_or(value.type_name())
                ),
            ),
        )
    })
}

/// Helper: extract `&ChanReceiver` from a Value or return a type error.
pub(super) fn extract_receiver<'a>(
    value: &'a Value,
    prim_name: &str,
    ctx: &mut NativeCtx,
) -> Result<&'a ChanReceiver, (SignalBits, Value)> {
    value.as_external::<ChanReceiver>().ok_or_else(|| {
        (
            SIG_ERROR,
            ctx.error(
                "type-error",
                format!(
                    "{}: expected chan/receiver, got {}",
                    prim_name,
                    value.external_type_name().unwrap_or(value.type_name())
                ),
            ),
        )
    })
}

/// Validate that `arg` is a non-empty array whose every element is a
/// `chan/receiver` Value, then invoke `f` with a slice of refs to each
/// underlying `ChanReceiver`.  Errors short-circuit out; otherwise the
/// closure's result is returned.
///
/// Both `chan/try-select` and `chan/wait-ready`'s post-register re-check
/// need the same validation + receiver-slice prep, but each then
/// borrows the inner `Option<Receiver>` cells slightly differently
/// (try-select errors on closed, wait-ready falls through to yield).
/// Passing a closure keeps the borrow lifetimes self-contained.
pub(super) fn with_receivers<R>(
    arg: &Value,
    op_name: &str,
    ctx: &mut NativeCtx,
    f: impl FnOnce(&[&ChanReceiver], &mut NativeCtx) -> R,
) -> Result<R, (SignalBits, Value)> {
    let vec = arg.array_mut_read().ok_or_else(|| {
        (
            SIG_ERROR,
            ctx.error(
                "type-error",
                format!(
                    "{}: expected array of receivers, got {}",
                    op_name,
                    arg.type_name()
                ),
            ),
        )
    })?;
    if vec.is_empty() {
        return Err((
            SIG_ERROR,
            ctx.error(
                "value-error",
                format!("{}: receivers array is empty", op_name),
            ),
        ));
    }
    let mut recvs: Vec<&ChanReceiver> = Vec::with_capacity(vec.len());
    for (i, val) in vec.iter().enumerate() {
        let cr = val.as_external::<ChanReceiver>().ok_or_else(|| {
            (
                SIG_ERROR,
                ctx.error(
                    "type-error",
                    format!(
                        "{}: element {} is not a chan/receiver, got {}",
                        op_name,
                        i,
                        val.external_type_name().unwrap_or(val.type_name())
                    ),
                ),
            )
        })?;
        recvs.push(cr);
    }
    Ok(f(&recvs, ctx))
}

/// `(chan)` or `(chan capacity)`
///
/// Returns `[sender receiver]` as an array.
pub(super) fn prim_chan_new(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let (tx, rx) = if args.is_empty() {
        crossbeam_channel::unbounded()
    } else {
        let cap = match args[0].as_int() {
            Some(n) if n >= 0 => n as usize,
            Some(n) => {
                return (
                    SIG_ERROR,
                    ctx.error(
                        "value-error",
                        format!("chan: capacity must be non-negative, got {}", n),
                    ),
                );
            }
            None => {
                return type_error!(ctx, args[0], "chan", "integer for capacity");
            }
        };
        crossbeam_channel::bounded(cap)
    };

    let shared = Shared::new(ctx.heap_mut().trace_cell());
    let sender = ctx.external("chan/sender", ChanSender::new(tx, Arc::clone(&shared)));
    let receiver = ctx.external("chan/receiver", ChanReceiver::new(rx, shared));
    (SIG_OK, ctx.array(vec![sender, receiver]))
}

/// `(chan/send sender msg)` — non-blocking send.
///
/// Returns `[:ok]`, `[:full]`, or `[:disconnected]`. A heap message on a
/// channel a half of which has left its thread crosses as a parcel, and one
/// the move policy refuses raises `:send-error` (docs/impl/send/channels.md).
/// A message whose last use is this call moves with no copy where it can
/// (docs/impl/send/detach.md).
pub(super) fn prim_chan_send(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let sender = match extract_sender(&args[0], "chan/send", ctx) {
        Ok(s) => s,
        Err(e) => return e,
    };

    let inner = sender.0.borrow();
    let tx = match inner.as_ref() {
        Some(tx) => tx,
        None => return (SIG_OK, ctx.array(vec![Value::keyword("disconnected")])),
    };

    let msg = args[1];
    let sealed = msg.is_heap() && sender.1.phase() != Phase::Local;
    let message = if sealed {
        // A full channel answers before the detach or the seal moves anything.
        if tx.is_full() {
            return (SIG_OK, ctx.array(vec![Value::keyword("full")]));
        }
        if let Some(parcel) = ctx.detach_offered(1, msg) {
            Message::Sealed(parcel)
        } else {
            match ctx.seal_parcel(msg) {
                Ok(parcel) => Message::Sealed(parcel),
                Err(e) => {
                    let text = format!("chan/send: cannot send {}", e.refusal());
                    return (SIG_ERROR, ctx.error("send-error", text));
                }
            }
        }
    } else {
        Message::Value(msg)
    };

    // A race that fills the channel after the check drops the parcel.
    match tx.try_send(message) {
        Ok(()) => {
            // A message the frame moved here is the buffer's reference
            // already (docs/impl/send/detach.md).
            if !sealed && ctx.offered(1) {
                ctx.take_offer(1);
            } else if !sealed {
                retain_sent_message(ctx, msg);
            }
            sender.1.wake_all();
            (SIG_OK, ctx.array(vec![Value::keyword("ok")]))
        }
        Err(TrySendError::Full(_)) => (SIG_OK, ctx.array(vec![Value::keyword("full")])),
        Err(TrySendError::Disconnected(_)) => {
            (SIG_OK, ctx.array(vec![Value::keyword("disconnected")]))
        }
    }
}

/// `(chan/recv receiver)` — non-blocking receive.
///
/// Returns `[:ok msg]`, `[:empty]`, or `[:disconnected]`.
pub(super) fn prim_chan_recv(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let receiver = match extract_receiver(&args[0], "chan/recv", ctx) {
        Ok(r) => r,
        Err(e) => return e,
    };

    match next(&[receiver]) {
        Ok(Next::Got(_, m)) => deliver(ctx, "chan/recv", m, |ctx, v| {
            ctx.array(vec![Value::keyword("ok"), v])
        }),
        Ok(Next::Empty) => (SIG_OK, ctx.array(vec![Value::keyword("empty")])),
        Ok(Next::Disconnected) | Err(_) => {
            (SIG_OK, ctx.array(vec![Value::keyword("disconnected")]))
        }
    }
}

/// `(chan/clone sender)` — clone the sender half.
pub(super) fn prim_chan_clone(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let sender = match extract_sender(&args[0], "chan/clone", ctx) {
        Ok(s) => s,
        Err(e) => return e,
    };

    let inner = sender.0.borrow();
    match inner.as_ref() {
        Some(tx) => {
            let cloned = tx.clone();
            (
                SIG_OK,
                ctx.external(
                    "chan/sender",
                    ChanSender::new(cloned, Arc::clone(&sender.1)),
                ),
            )
        }
        None => (
            SIG_ERROR,
            ctx.error("state-error", "chan/clone: sender is closed"),
        ),
    }
}

/// `(chan/close sender)` — close the sender half.
///
/// Drops the inner `Sender`, disconnecting the channel from this end.
/// Wakes any parked `chan/select` so it observes `[:disconnected]` once
/// every sender clone is gone (crossbeam reports the channel as
/// disconnected only after the last sender drops).
pub(super) fn prim_chan_close(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let sender = match extract_sender(&args[0], "chan/close", ctx) {
        Ok(s) => s,
        Err(e) => return e,
    };

    sender.0.borrow_mut().take();
    sender.1.wake_all();
    (SIG_OK, Value::NIL)
}

/// `(chan/close-recv receiver)` — close the receiver half.
///
/// Drops the inner `Receiver`, disconnecting the channel from this end.
/// Wakes any parked `chan/select` so it observes `[:disconnected]`.
pub(super) fn prim_chan_close_recv(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let receiver = match extract_receiver(&args[0], "chan/close-recv", ctx) {
        Ok(r) => r,
        Err(e) => return e,
    };

    receiver.0.borrow_mut().take();
    receiver.1.wake_all();
    (SIG_OK, Value::NIL)
}

mod select;
pub(super) use select::*;
