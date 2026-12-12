// audited: 2026-12-07
//! The walk's carried arm: reserve a slot in the scratch region, and record the Rust-side object a parcel carries for it.
//!
//! docs/impl/send/walk.md
//! docs/impl/send/parcel.md
//!
//! The copy is a value that points at the slot, and the slot holds zeros
//! until the attach builds the value there. So nothing may read through a
//! carried copy before then, which the finish pass checks for every sorted
//! container.

use crate::hir::region::RuntimeRegion;
use crate::value::fiberheap::FiberHeap;
use crate::value::heap::HeapObject;
use crate::value::Value;

use super::super::format::Ctor;
use super::super::parcel::carried::{Carried, Traits};
use super::crossing::Crossing;
use super::policy::Class;
use super::walk::Walk;
use super::ImageError;

/// Carry `v`, whose object is `obj`, in a slot of `region`. `traits` is what
/// the source's traits slot crosses as. The slot enters the visited map, so
/// every reference to the source names the one slot.
pub(super) fn carry(
    heap: &mut FiberHeap,
    region: RuntimeRegion,
    v: Value,
    obj: &HeapObject,
    traits: Crossing,
    walk: &mut Walk,
) -> Result<Value, ImageError> {
    let traits = match traits {
        Crossing::None => Traits::None,
        Crossing::Body(table) => Traits::Table(table),
        Crossing::Reconstruct(Ctor::DefaultTraits(tag)) => Traits::Default(tag),
        Crossing::Reconstruct(other) => unreachable!("a traits slot never rebuilds {other:?}"),
    };
    let entry = Carried::take(v, obj, traits)
        .map_err(|what| walk.policy.refused(Class::ChannelOrType, what))?;
    let slot = heap.reserve_slot(region);
    let copy = Value::from_heap_ptr(slot.addr() as *const (), v.to_bits().0);
    walk.visited.insert(v.payload as usize, copy);
    walk.carry(slot, entry);
    Ok(copy)
}
