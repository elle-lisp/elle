// audited: 2026-11-30
//! The select primitives: poll a set of receivers, or park the fiber until one is ready.
//!
//! docs/threads.md
//! docs/io/timeout.md
//!
//! Both read a receiver set through the one receive in receive.rs, which
//! reads each prefix before the crossbeam buffers.

use super::*;
use crate::primitives::kwarg::extract_bound;

/// `(chan/try-select receivers)` — non-blocking poll over receivers.
///
/// Returns `[index msg]` if some receiver has a value ready right now,
/// `[:empty]` if none are ready, or `[:disconnected]` if the ready
/// receiver was observed disconnected.  Errors if any receiver in the
/// array is already closed (via `chan/close-recv`).  Never yields and
/// never blocks — this is the building block the Lisp-level
/// `chan/select` uses to retry after a `chan/wait-ready` wake.
pub(in crate::primitives::chan) fn prim_chan_try_select(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    match with_receivers(&args[0], "chan/try-select", ctx, |recvs, ctx| {
        match next(recvs) {
            Ok(Next::Got(i, m)) => deliver(ctx, "chan/try-select", m, |ctx, v| {
                ctx.array(vec![Value::int(i as i64), v])
            }),
            Ok(Next::Empty) => (SIG_OK, ctx.array(vec![Value::keyword("empty")])),
            Ok(Next::Disconnected) => (SIG_OK, ctx.array(vec![Value::keyword("disconnected")])),
            Err(i) => (
                SIG_ERROR,
                ctx.error(
                    "state-error",
                    format!("chan/try-select: receiver at index {} is closed", i),
                ),
            ),
        }
    }) {
        Ok(v) => v,
        Err(e) => e,
    }
}

/// `(chan/wait-ready receivers &named timeout deadline)`
///
/// Park the current fiber until any receiver in `receivers` is signaled
/// by a `chan/send` (or sender/receiver close), or until its bound passes
/// (docs/io/timeout.md).  Three possible returns:
///
/// - `[:ready index msg]` — fast path: after registering the wake fd in
///   every receiver's `WakeList`, a final receive found a message
///   already waiting.  No yield happened; the caller can use
///   the returned `index`/`msg` directly without calling
///   `chan/try-select`.
/// - `[:disconnected]` — same fast path, but the ready receiver was
///   disconnected.
/// - `nil` — the primitive yielded; the fiber was parked on the wake
///   fd until POLLIN or the bound fired.  Caller must follow up with
///   `chan/try-select` to actually pick a ready receiver (and re-park
///   if the wake turned out to be spurious; the Lisp `chan/select`
///   wrapper handles this).
///
/// Allocates one wake fd (eventfd on Linux, pipe2 elsewhere) and
/// registers it in every receiver's `WakeList`.  A successful
/// `chan/send` on any of those channels writes a wake byte; the
/// scheduler observes POLLIN via `IORING_OP_POLL_ADD` (or `poll(2)` on
/// the thread-pool backend) and resumes this fiber.  The
/// `ChanSelectGuard` carried by the IoRequest deregisters and closes
/// the fd on completion, cancellation, or aborted submission.
pub(in crate::primitives::chan) fn prim_chan_wait_ready(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    // Parse the bound before any allocation so a bad bound cleans up
    // nothing.  No bound means wait forever.
    let bound = match extract_bound(args, 1, "chan/wait-ready", ctx) {
        Ok(b) => b,
        Err(e) => return e,
    };

    match with_receivers(&args[0], "chan/wait-ready", ctx, |recvs, ctx| {
        // The selecting instance's trace cell — carried into the wake fds and the
        // park guard so their `chan_trace` lines gate on this instance's trace.
        let trace = ctx.heap_mut().trace_cell();
        let wake_lists: Vec<Arc<WakeList>> = recvs.iter().map(|r| Arc::clone(&r.1.wake)).collect();

        let (poll_fd, wake_fd) = match make_wake_fd(&trace) {
            Ok(pair) => pair,
            Err(e) => {
                return (
                    SIG_ERROR,
                    ctx.error(
                        "io-error",
                        format!("chan/wait-ready: failed to allocate wake fd: {}", e),
                    ),
                );
            }
        };

        // Register the *wake* fd in every receiver's wake list — the
        // write-side fd (same as poll_fd on Linux's eventfd, distinct
        // on pipe-based platforms).  Doing this *before* the
        // post-register re-check below means any send happening from
        // this moment on writes to our wake fd (counter semantics on
        // eventfd, byte-buffer semantics on pipe), so the upcoming
        // POLL_ADD / poll(2) returns POLLIN immediately even if the
        // kernel hasn't yet armed the poll when the send fires.
        for wl in &wake_lists {
            wl.register(wake_fd);
        }

        // Close the cross-thread race window between the wrapper's first
        // chan/try-select and this register: a send that snuck in
        // between (with an empty wake-list and therefore no signal) is
        // still observed by this re-check.  If we find something
        // ready, do not yield — extract the value and return [:ready i
        // v] so the caller can skip its own chan/try-select call.  A
        // closed receiver here falls through to the yield path; the
        // wake from chan/close-recv will unblock us promptly and the
        // wrapper's chan/try-select reports the closure.
        let recheck = match next(recvs) {
            Ok(Next::Got(i, m)) => Some(deliver(ctx, "chan/wait-ready", m, |ctx, v| {
                ctx.array(vec![Value::keyword("ready"), Value::int(i as i64), v])
            })),
            Ok(Next::Disconnected) => {
                Some((SIG_OK, ctx.array(vec![Value::keyword("disconnected")])))
            }
            Ok(Next::Empty) | Err(_) => None,
        };

        let guard = ChanSelectGuard::new(poll_fd, wake_fd, wake_lists, trace);
        if let Some(result) = recheck {
            // Nothing parks, so the guard's drop deregisters the wake fd and
            // closes the pair now.
            drop(guard);
            return result;
        }

        let cell = ChanSelectGuardCell::new(guard);
        let req = IoRequest::bounded(ctx, IoOp::ChanSelectPark(cell), Value::NIL, bound);
        (SIG_IO, req)
    }) {
        Ok(v) => v,
        Err(e) => e,
    }
}
