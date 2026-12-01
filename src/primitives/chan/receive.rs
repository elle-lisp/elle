// audited: 2026-11-30
//! The one receive: the next message of a set of receivers, each prefix first, and what a received message answers.
//!
//! docs/impl/send/channels.md
//! docs/threads.md

use super::*;
use crate::image::Attached;
use crate::primitives::ctx::NativeCtx;

/// What a receive over a set of receivers finds.
pub(super) enum Next {
    /// The message of the receiver at this index.
    Got(usize, Message),
    /// No receiver has a message.
    Empty,
    /// The ready receiver has no message, and its channel no sender.
    Disconnected,
}

/// The next message of `recvs`: each receiver's prefix in index order, then
/// the crossbeam buffers. A closed receiver answers its index as the error.
pub(super) fn next(recvs: &[&ChanReceiver]) -> Result<Next, usize> {
    let borrows: Vec<_> = recvs.iter().map(|r| r.0.borrow()).collect();
    let mut open = Vec::with_capacity(borrows.len());
    for (i, b) in borrows.iter().enumerate() {
        open.push(b.as_ref().ok_or(i)?);
    }
    for (i, r) in recvs.iter().enumerate() {
        if let Some(m) = r.1.pop_prefix() {
            return Ok(Next::Got(i, m));
        }
    }
    if let [rx] = open[..] {
        return Ok(match rx.try_recv() {
            Ok(m) => Next::Got(0, m),
            Err(TryRecvError::Empty) => Next::Empty,
            Err(TryRecvError::Disconnected) => Next::Disconnected,
        });
    }
    let mut sel = crossbeam_channel::Select::new();
    for rx in &open {
        sel.recv(rx);
    }
    let next = match sel.try_select() {
        Ok(oper) => {
            let i = oper.index();
            match oper.recv(open[i]) {
                Ok(m) => Next::Got(i, m),
                Err(_) => Next::Disconnected,
            }
        }
        Err(_) => Next::Empty,
    };
    Ok(next)
}

/// Answer `message` in this ctx's heap, as what `answer` builds around its
/// value. A heap value releases its buffer's retain once the answer holds it.
/// A parcel attaches, and releases the attach's reference once the answer
/// holds the root. `op` names the primitive in a refused attach's error.
pub(super) fn deliver(
    ctx: &mut NativeCtx,
    op: &str,
    message: Message,
    answer: impl FnOnce(&mut NativeCtx, Value) -> Value,
) -> (SignalBits, Value) {
    match message {
        Message::Value(v) => {
            debug_assert!(
                !v.is_heap() || ctx.heap_mut().owning_region_of(v).is_some(),
                "{op}: a receive met a heap message of another store, which a route \
                 that runs the walk never delivers (docs/impl/send/channels.md)"
            );
            let result = answer(ctx, v);
            release_received_message(ctx, v);
            (SIG_OK, result)
        }
        Message::Sealed(parcel) => match ctx.attach_parcel(parcel) {
            Ok(Attached { root, region }) => {
                let result = answer(ctx, root);
                if let Some(region) = region {
                    ctx.heap_mut().decref_region(region);
                }
                (SIG_OK, result)
            }
            Err(e) => (
                SIG_ERROR,
                ctx.error(
                    "send-error",
                    format!("{op}: cannot receive {}", e.refusal()),
                ),
            ),
        },
    }
}
