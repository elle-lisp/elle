// audited: 2026-11-30
//! The channel step of a seal: stage each carried receiver's buffer as parcels, then commit every channel the send settles.
//!
//! docs/impl/send/channels.md
//! docs/impl/send/parcel.md
//!
//! A stage reads and seals, and changes no phase, so a refusal anywhere in a
//! send leaves every channel as it was. Only the outermost seal commits.

use std::sync::Arc;

use crate::primitives::chan::{Phase, Shared};
use crate::symbol::SymbolTable;
use crate::value::fiberheap::{FiberHeap, SlotAddr};

use super::carried::{Carried, Half};
use super::{ImageError, Parcel};

/// The channels one send settles: each buffer it stages, and each channel
/// whose sender it carries.
#[derive(Default)]
pub(super) struct Crossing {
    staged: Vec<Staged>,
    senders: Vec<Arc<Shared>>,
}

/// A channel whose buffer the send drains, with the parcel staged for each
/// heap value its prefix holds, by place.
struct Staged {
    channel: Arc<Shared>,
    parcels: Vec<(usize, Parcel)>,
}

impl Crossing {
    /// Stage the buffer of each carried receiver's channel, unless the
    /// channel is sealed or this send already stages it. A buffered value's
    /// own seal stages into this crossing too. A refusal fails the whole send,
    /// and a prefix keeps what the drain moved into it.
    pub(super) fn stage(
        &mut self,
        heap: &mut FiberHeap,
        memo: &SymbolTable,
        carried: &[(SlotAddr, Carried)],
    ) -> Result<(), ImageError> {
        for (_, entry) in carried {
            match entry.half() {
                None => {}
                Some(Half::Sender(channel)) => self.senders.push(Arc::clone(channel)),
                Some(Half::Receiver(rx, channel)) => {
                    if channel.phase() == Phase::Sealed || self.stages(channel) {
                        continue;
                    }
                    let k = self.staged.len();
                    self.staged.push(Staged {
                        channel: Arc::clone(channel),
                        parcels: Vec::new(),
                    });
                    for (at, value) in channel.drain(rx) {
                        let parcel = Parcel::seal_within(heap, memo, value, self)?;
                        self.staged[k].parcels.push((at, parcel));
                    }
                }
            }
        }
        Ok(())
    }

    fn stages(&self, channel: &Arc<Shared>) -> bool {
        self.staged.iter().any(|s| Arc::ptr_eq(&s.channel, channel))
    }

    /// Put each staged parcel in its value's place and release the retain
    /// the value held, seal each staged channel, cross each carried sender's,
    /// and wake every selector they list. Nothing here can fail.
    pub(super) fn commit(self, heap: &mut FiberHeap) {
        let mut settled = Vec::with_capacity(self.staged.len() + self.senders.len());
        for Staged { channel, parcels } in self.staged {
            for value in channel.replace(parcels) {
                let region = crate::value::arena::region_of(heap, value);
                crate::value::arena::decref_region(heap, region);
            }
            channel.advance(Phase::Sealed);
            settled.push(channel);
        }
        for channel in self.senders {
            channel.advance(Phase::Crossed);
            settled.push(channel);
        }
        for channel in &settled {
            channel.wake_all();
        }
    }
}
