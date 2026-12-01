// audited: 2026-11-30
//! A channel's message, and the record every half of one channel shares: its wake list, its phase and its prefix.
//!
//! docs/impl/send/channels.md
//! docs/threads.md

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crossbeam_channel::Receiver;

use crate::config::TraceCell;
use crate::image::Parcel;
use crate::value::Value;

use super::WakeList;

/// What a channel's crossbeam buffer and prefix hold
/// (docs/impl/send/channels.md).
pub(crate) enum Message {
    /// An immediate, or a heap value of the channel's home thread.
    Value(Value),
    /// A heap message sealed for a store that is not the sender's.
    Sealed(Parcel),
}

// SAFETY: a heap `Value` enters only a channel whose every half is on its home
// thread, and a receiver that leaves first seals every heap `Value` waiting for
// it, so no other thread reads one. An immediate owns nothing, and a parcel is
// `Send`.
unsafe impl Send for Message {}

/// How far a channel's halves have spread. It only moves forward.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(crate) enum Phase {
    /// No half has left the home thread.
    Local = 0,
    /// A sender has left, and the buffer may hold home-thread heap values.
    Crossed = 1,
    /// A receiver has left, and no home-thread heap value waits anywhere.
    Sealed = 2,
}

/// The record every half of one channel holds (docs/impl/send/channels.md).
pub(crate) struct Shared {
    /// The write fds of the selectors parked on this channel. A parked
    /// selector's guard holds this `Arc` too.
    pub(crate) wake: Arc<WakeList>,
    /// A `Phase`, as its discriminant.
    phase: AtomicU8,
    /// What a receive reads before the crossbeam buffer: the messages a
    /// receiver's crossing moved out of it, in order.
    prefix: Mutex<VecDeque<Message>>,
}

impl Shared {
    /// A new channel's record. Its wake list carries `trace`, the creating
    /// instance's trace cell, so a `--trace=chan` line gates on that instance.
    pub(crate) fn new(trace: TraceCell) -> Arc<Shared> {
        Self::at(trace, Phase::Local)
    }

    /// A thread's completion channel's record. It is born sealed, because its
    /// sender moves to the worker with no walk and carries one integer.
    pub(crate) fn sealed(trace: TraceCell) -> Arc<Shared> {
        Self::at(trace, Phase::Sealed)
    }

    fn at(trace: TraceCell, phase: Phase) -> Arc<Shared> {
        Arc::new(Shared {
            wake: WakeList::new(trace),
            phase: AtomicU8::new(phase as u8),
            prefix: Mutex::new(VecDeque::new()),
        })
    }

    /// How far this channel's halves have spread.
    pub(crate) fn phase(&self) -> Phase {
        match self.phase.load(Ordering::Acquire) {
            0 => Phase::Local,
            1 => Phase::Crossed,
            _ => Phase::Sealed,
        }
    }

    /// Move the phase forward to `to`. A later phase stays.
    pub(crate) fn advance(&self, to: Phase) {
        self.phase.fetch_max(to as u8, Ordering::AcqRel);
    }

    /// Signal every selector parked on this channel.
    pub(crate) fn wake_all(&self) {
        self.wake.wake_all();
    }

    /// Take the first message of the prefix.
    pub(super) fn pop_prefix(&self) -> Option<Message> {
        self.prefix().pop_front()
    }

    /// Move every message in `rx`'s buffer to the back of the prefix, and
    /// answer the place and the value of each heap `Value` the prefix holds.
    pub(crate) fn drain(&self, rx: &Receiver<Message>) -> Vec<(usize, Value)> {
        let mut prefix = self.prefix();
        prefix.extend(rx.try_iter());
        prefix
            .iter()
            .enumerate()
            .filter_map(|(at, m)| match m {
                Message::Value(v) if v.is_heap() => Some((at, *v)),
                _ => None,
            })
            .collect()
    }

    /// Put each staged parcel in the place of the value it copies, and answer
    /// the values it displaced, whose retains the caller releases.
    pub(crate) fn replace(&self, staged: Vec<(usize, Parcel)>) -> Vec<Value> {
        let mut prefix = self.prefix();
        staged
            .into_iter()
            .map(
                |(at, parcel)| match std::mem::replace(&mut prefix[at], Message::Sealed(parcel)) {
                    Message::Value(v) => v,
                    Message::Sealed(_) => unreachable!("a stage seals only a value"),
                },
            )
            .collect()
    }

    fn prefix(&self) -> MutexGuard<'_, VecDeque<Message>> {
        self.prefix
            .lock()
            .expect("a channel's prefix lock is poisoned")
    }
}
