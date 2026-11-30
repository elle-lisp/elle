// audited: 2026-11-29
//! A channel's message, and the record every half of one channel shares: the wake list its parked selectors wait on.
//!
//! docs/impl/send/channels.md
//! docs/threads.md

use std::sync::Arc;

use crate::config::TraceCell;
use crate::value::Value;

use super::WakeList;

/// What a channel's crossbeam buffer holds (docs/impl/send/channels.md).
pub(crate) enum Message {
    /// The value itself.
    Value(Value),
}

// SAFETY: the scheduler contract guarantees that a value sent through a
// channel is either immutable or not read on the sending side after the send.
unsafe impl Send for Message {}

/// The record every half of one channel holds (docs/impl/send/channels.md).
pub(crate) struct Shared {
    /// The write fds of the selectors parked on this channel. A parked
    /// selector's guard holds this `Arc` too.
    pub(crate) wake: Arc<WakeList>,
}

impl Shared {
    /// A new channel's record. Its wake list carries `trace`, the creating
    /// instance's trace cell, so a `--trace=chan` line gates on that instance.
    pub(crate) fn new(trace: TraceCell) -> Arc<Shared> {
        Arc::new(Shared {
            wake: WakeList::new(trace),
        })
    }

    /// Signal every selector parked on this channel.
    pub(crate) fn wake_all(&self) {
        self.wake.wake_all();
    }
}
