// audited: 2026-11-30
//! A carried value: the Rust-side object a parcel holds for a slot the sender reserved, and what its traits slot crosses as.
//!
//! docs/impl/send/walk.md
//! docs/impl/send/parcel.md
//!
//! The walk takes the object from the source value, and the attach builds the
//! value around it on the receiving thread. Every entry is `Send` by its own
//! types, and none holds an `Rc`.

use std::sync::Arc;

use crate::ffi::types::TypeDesc;
use crate::port::Port;
use crate::primitives::chan::{
    clone_receiver, clone_sender, ChanReceiver, ChanSender, Message, Shared,
};
use crate::value::build::external_object;
use crate::value::fiberheap::FiberHeap;
use crate::value::heap::{HeapObject, HeapTag};
use crate::value::Value;

use super::super::format::Stdio;

/// The Rust-side object of one carried value.
enum Object {
    /// A clone of a channel's crossbeam sender, and its shared record.
    Sender(crossbeam_channel::Sender<Message>, Arc<Shared>),
    /// A clone of a channel's crossbeam receiver, and its shared record.
    Receiver(crossbeam_channel::Receiver<Message>, Arc<Shared>),
    /// Which standard stream a port is.
    Port(Stdio),
    /// A clone of an FFI type descriptor.
    Type(TypeDesc),
}

/// What a carried value's traits slot crosses as.
pub(crate) enum Traits {
    /// Nil.
    None,
    /// The copy of a user table, which lies in the parcel's own pages.
    Table(Value),
    /// The receiver's own default traitset for a tag.
    Default(HeapTag),
}

/// One carried value of a parcel (docs/impl/send/walk.md).
pub(crate) struct Carried {
    object: Object,
    traits: Traits,
}

/// A carried channel half, which the channel step of a seal settles
/// (docs/impl/send/channels.md).
pub(crate) enum Half<'a> {
    Sender(&'a Arc<Shared>),
    Receiver(&'a crossbeam_channel::Receiver<Message>, &'a Arc<Shared>),
}

impl Carried {
    /// The channel half this entry carries, if it carries one.
    pub(crate) fn half(&self) -> Option<Half<'_>> {
        match &self.object {
            Object::Sender(_, shared) => Some(Half::Sender(shared)),
            Object::Receiver(rx, shared) => Some(Half::Receiver(rx, shared)),
            Object::Port(_) | Object::Type(_) => None,
        }
    }

    /// The entry for `v`, whose object is `obj`, with `traits`. A refusal
    /// answers what stops the carry, for the walk to word under its policy.
    pub(crate) fn take(v: Value, obj: &HeapObject, traits: Traits) -> Result<Carried, String> {
        let object = match obj {
            HeapObject::FFIType(desc) => Object::Type(desc.clone()),
            HeapObject::External { obj: external, .. } => match external.type_name {
                "chan/sender" => clone_sender(&v)
                    .map(|(tx, shared)| Object::Sender(tx, shared))
                    .ok_or("a closed chan/sender has no channel to carry")?,
                "chan/receiver" => clone_receiver(&v)
                    .map(|(rx, shared)| Object::Receiver(rx, shared))
                    .ok_or("a closed chan/receiver has no channel to carry")?,
                "port" => v
                    .as_external::<Port>()
                    .and_then(|p| Stdio::of(p.kind()))
                    .map(Object::Port)
                    .ok_or("a port that is no standard stream has nothing to carry")?,
                name => return Err(format!("a {name} external has nothing to carry")),
            },
            other => return Err(format!("{:?} has nothing to carry", other.tag())),
        };
        Ok(Carried { object, traits })
    }

    /// The default traitset this entry's traits slot names, if any.
    pub(crate) fn default_tag(&self) -> Option<HeapTag> {
        match self.traits {
            Traits::Default(tag) => Some(tag),
            Traits::None | Traits::Table(_) => None,
        }
    }

    /// The object the receiving `heap` writes into the reserved slot, built on
    /// its thread. The attach has already resolved every default traitset.
    pub(crate) fn build(self, heap: &FiberHeap) -> HeapObject {
        let traits = match self.traits {
            Traits::None => Value::NIL,
            Traits::Table(table) => table,
            Traits::Default(tag) => heap.default_traits_for(tag),
        };
        match self.object {
            Object::Sender(tx, shared) => {
                external_object("chan/sender", ChanSender::new(tx, shared), traits)
            }
            Object::Receiver(rx, shared) => {
                external_object("chan/receiver", ChanReceiver::new(rx, shared), traits)
            }
            Object::Port(stream) => external_object("port", stream.open(), traits),
            Object::Type(desc) => HeapObject::FFIType(desc),
        }
    }
}
