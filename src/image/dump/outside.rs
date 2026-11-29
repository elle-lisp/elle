// audited: 2026-11-29
//! The walk's arm for what no body holds: a port, a channel half, an FFI type descriptor and every other resource.
//!
//! docs/impl/send/walk.md
//! docs/impl/image/sealing.md
//!
//! Each such value falls in one row of the policy table, and the column
//! refuses it or carries it. A carried value goes to carry.rs, which reserves
//! the slot a parcel's attach fills (docs/impl/send/parcel.md).

use crate::hir::region::RuntimeRegion;
use crate::port::Port;
use crate::value::fiberheap::FiberHeap;
use crate::value::heap::HeapObject;
use crate::value::Value;

use super::super::format::Stdio;
use super::crossing::Crossing;
use super::policy::{Class, Verdict};
use super::walk::Walk;
use super::ImageError;

/// Answer `v`, whose object is `obj`, as its row's verdict says. `traits` is
/// what a carried copy's traits slot crosses as.
pub(super) fn copy_outside(
    heap: &mut FiberHeap,
    region: RuntimeRegion,
    v: Value,
    obj: &HeapObject,
    traits: Crossing,
    walk: &mut Walk,
) -> Result<Value, ImageError> {
    let (class, what) = classify(v, obj);
    match walk.verdict(class) {
        Verdict::Carry => super::carry::carry(heap, region, v, obj, traits, walk),
        _ => Err(walk.policy.refused(class, what)),
    }
}

/// The row `v` falls in, and the words its refusal names it by.
fn classify(v: Value, obj: &HeapObject) -> (Class, String) {
    match obj {
        HeapObject::External { obj: external, .. } => match external.type_name {
            "chan/sender" | "chan/receiver" => (
                Class::ChannelOrType,
                format!("a {} external belongs to this process", external.type_name),
            ),
            "port" => match v.as_external::<Port>().map(|p| p.kind()) {
                Some(kind) if Stdio::of(kind).is_some() => (
                    Class::Stdio,
                    format!("a {kind:?} port outside a parameter's default has no slot to rebuild"),
                ),
                Some(kind) => (
                    Class::Resource,
                    format!("a {kind:?} port owns a descriptor this process opened"),
                ),
                None => (Class::Resource, "a port external holds no port".to_string()),
            },
            name => (
                Class::Resource,
                format!("a {name} external owns what no copy can carry"),
            ),
        },
        HeapObject::FFIType(_) => (
            Class::ChannelOrType,
            "an FFIType descriptor belongs to this process".to_string(),
        ),
        other => (
            Class::Resource,
            format!("{:?} owns what no copy can carry", other.tag()),
        ),
    }
}
