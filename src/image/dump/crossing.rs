// audited: 2026-11-30
//! The two fields that may name a process-owned resource, and the three
//! answers each one crosses as.
//!
//! A field holds program data, a reconstruction the receiving instance
//! answers for itself, or a value that fails the seal. The policy decides
//! which, row by row, and decides on a parameter's id beside its default.
//!
//! docs/impl/image/sealing.md
//! docs/impl/send/walk.md
//! docs/impl/send/bytes.md

use crate::hir::region::RuntimeRegion;
use crate::port::Port;
use crate::value::fiberheap::FiberHeap;
use crate::value::Value;

use super::super::format::{Ctor, Stdio};
use super::copy::copy_value;
use super::policy::{Class, Verdict};
use super::walk::Walk;
use super::ImageError;

/// What the copy of an object carries in a field that may name a
/// process-owned resource (docs/impl/image/sealing.md).
pub(super) enum Crossing {
    /// Nothing: the source field was nil.
    None,
    /// The receiving instance's own value, named by a constructor. The copy
    /// carries nil until that instance fills the slot in.
    Reconstruct(Ctor),
    /// A copy in the sealed region: program data, or a carried value's slot.
    Body(Value),
}

impl Crossing {
    /// What the copy is built with. The receiving instance writes a
    /// reconstructed slot, so the copy leaves it nil and the emitter zeroes it.
    pub(super) fn value(&self) -> Value {
        match self {
            Crossing::Body(v) => *v,
            _ => Value::NIL,
        }
    }
}

/// Decide what a source object's `traits` field crosses as, copying a user
/// table into `region` on the way.
///
/// The identity test runs over the whole default table rather than the
/// object's own tag: one traitset serves several tags, and `with-traits` can
/// attach any of them to any value.
pub(super) fn copy_traits(
    heap: &mut FiberHeap,
    region: RuntimeRegion,
    traits: Value,
    walk: &mut Walk,
) -> Result<Crossing, ImageError> {
    let Some(ptr) = traits.as_heap_ptr() else {
        return Ok(Crossing::None);
    };
    let default = heap
        .default_traits_table()
        .iter()
        .position(|t| t.as_heap_ptr() == Some(ptr));
    if let Some(i) = default {
        let tag = super::super::format::tag_from_u64(i as u64)?;
        return match walk.verdict(Class::DefaultTraits) {
            Verdict::Rebuild => Ok(Crossing::Reconstruct(Ctor::DefaultTraits(tag))),
            other => unreachable!("every column rebuilds a default traitset, not {other:?}"),
        };
    }
    Ok(Crossing::Body(copy_value(heap, region, traits, walk)?))
}

/// Decide what the `default` field of the `Parameter` of id `id` crosses as,
/// once the column has admitted the id (docs/impl/send/bytes.md).
///
/// An `External` is the one thing a default may hold that is not sealed data,
/// and among externals only a standard stream travels: the receiving instance
/// opens its own, or a move carries it in a reserved slot, as the walk carries
/// one anywhere else. Everything else fails the seal here, naming what it met.
pub(super) fn copy_default(
    heap: &mut FiberHeap,
    region: RuntimeRegion,
    (id, default): (u32, Value),
    walk: &mut Walk,
) -> Result<Crossing, ImageError> {
    walk.unless_admitted(Class::LateParameter, || {
        super::policy::portable_parameter(id)
    })?;
    let Some(type_name) = default.external_type_name() else {
        return Ok(Crossing::Body(copy_value(heap, region, default, walk)?));
    };
    let kind = default.as_external::<Port>().map(|p| p.kind());
    match kind.and_then(Stdio::of) {
        Some(stream) => match walk.verdict(Class::StdioDefault) {
            Verdict::Rebuild => Ok(Crossing::Reconstruct(Ctor::StdioPort(stream))),
            Verdict::Carry => Ok(Crossing::Body(copy_value(heap, region, default, walk)?)),
            other => unreachable!("a stdio default is rebuilt or carried, not {other:?}"),
        },
        None => Err(walk.policy.refused(
            Class::Resource,
            match kind {
                Some(kind) => {
                    format!("a {kind:?} port owns a descriptor this process opened")
                }
                None => format!(
                    "a parameter's default holds a {type_name} external, which no seal can rebuild"
                ),
            },
        )),
    }
}
