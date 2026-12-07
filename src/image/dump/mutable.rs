// audited: 2026-12-05
//! The walk's arms for a mutable store and a capture cell: reserve the shell, then fill it through the store funnels.
//!
//! docs/impl/send/walk.md
//! docs/impl/mutable.md
//! docs/impl/image/sealing.md
//!
//! A mutable value is its shell's address, and a closure stored in a store
//! can capture that store. So the shell enters the visited map before its
//! contents are walked, and a second visit answers the one copy. Every fill
//! goes through the tracked funnels, which count no self-edge.

use crate::hir::region::RuntimeRegion;
use crate::value::arena::{capture_store_with_rebind, extend_with_incref, lbox_store_with_rebind};
use crate::value::build;
use crate::value::fiberheap::FiberHeap;
use crate::value::heap::{deref, CellOrigin, HeapObject, HeapTag};
use crate::value::Value;

use super::copy::{copy_key, copy_value};
use super::crossing::Crossing;
use super::finish::Settle;
use super::policy::{Class, Policy, Verdict};
use super::walk::Walk;
use super::ImageError;

/// Copy `v`, whose object is `obj`, when it is a mutable store or a capture
/// cell, and hand every other variant to the arms for what no body holds.
/// `traits` is what the copy's traits slot crosses as.
pub(super) fn copy_store(
    heap: &mut FiberHeap,
    region: RuntimeRegion,
    v: Value,
    obj: &HeapObject,
    traits: Crossing,
    walk: &mut Walk,
) -> Result<Value, ImageError> {
    let tag = obj.tag();
    let key = v.payload as usize;
    let carried = traits.value();
    let policy = walk.policy;
    let borrowed = move || borrowed_store(policy, tag);
    let shell = match obj {
        HeapObject::CaptureCell { cell, origin, .. } => {
            return copy_cell(heap, region, key, (cell.get(), *origin), traits, walk)
        }
        HeapObject::LArrayMut { .. }
        | HeapObject::LStringMut { .. }
        | HeapObject::LBytesMut { .. }
        | HeapObject::LSetMut { .. }
        | HeapObject::LStructMut { .. }
        | HeapObject::LBox { .. }
            if walk.verdict(Class::Mutable) == Verdict::Refuse =>
        {
            return Err(walk
                .policy
                .refused(Class::Mutable, format!("{tag:?} is mutable state")));
        }
        // Bytes name no value, so these copy whole.
        HeapObject::LStringMut { data, .. } => {
            let text = String::from_utf8(data.try_read().ok_or_else(borrowed)?.to_vec())
                .expect("an @string holds UTF-8");
            build::string_mut_with_traits(heap, &text, carried, region)
        }
        HeapObject::LBytesMut { data, .. } => {
            let bytes = data.try_read().ok_or_else(borrowed)?.to_vec();
            build::bytes_mut_with_traits(heap, &bytes, carried, region)
        }
        HeapObject::LArrayMut { data, .. } => {
            let elements = data.try_read().ok_or_else(borrowed)?.to_vec();
            let shell = build::array_mut_with_traits(heap, &[], carried, region);
            reserve(walk, key, shell, &traits);
            let copies = copy_all(heap, region, &elements, walk)?;
            extend_with_incref(heap, shell, &copies);
            return Ok(shell);
        }
        HeapObject::LBox { cell, .. } => {
            let shell = build::lbox_with_traits(heap, Value::NIL, carried, region);
            reserve(walk, key, shell, &traits);
            let copy = copy_value(heap, region, cell.get(), walk)?;
            lbox_store_with_rebind(heap, shell, copy);
            return Ok(shell);
        }
        // A compare needs complete copies, so the finish pass fills these.
        HeapObject::LSetMut { data, .. } => {
            let members: Vec<Value> = data
                .try_read()
                .ok_or_else(borrowed)?
                .iter()
                .copied()
                .collect();
            let shell = build::set_mut_with_traits(heap, &[], carried, region);
            reserve(walk, key, shell, &traits);
            let members = copy_all(heap, region, &members, walk)?;
            walk.settle(Settle::Set { shell, members });
            return Ok(shell);
        }
        HeapObject::LStructMut { data, .. } => {
            let read = data.try_read().ok_or_else(borrowed)?;
            let source: Vec<_> = read.iter().map(|(k, v)| (*k, *v)).collect();
            drop(read);
            let shell = build::struct_mut_with_traits(heap, &[], carried, region);
            reserve(walk, key, shell, &traits);
            let mut entries = Vec::with_capacity(source.len());
            for (k, v) in source {
                let k = copy_key(heap, region, k, walk)?;
                entries.push((k, copy_value(heap, region, v, walk)?));
            }
            walk.settle(Settle::Struct { shell, entries });
            return Ok(shell);
        }
        other => return super::outside::copy_outside(heap, region, v, other, traits, walk),
    };
    reserve(walk, key, shell, &traits);
    Ok(shell)
}

/// The refusal of a store a Rust-side write holds borrowed.
fn borrowed_store(policy: Policy, tag: HeapTag) -> ImageError {
    policy.refused(
        Class::Mutable,
        format!("the {tag:?} is borrowed by a write in progress, so no copy can read it"),
    )
}

/// Copy a capture cell holding `content`, minted with `origin`: snapped to
/// its content, copied as a cell, or refused, as the column says.
fn copy_cell(
    heap: &mut FiberHeap,
    region: RuntimeRegion,
    key: usize,
    (content, origin): (Value, CellOrigin),
    traits: Crossing,
    walk: &mut Walk,
) -> Result<Value, ImageError> {
    let class = match origin {
        CellOrigin::Compiled { mutated: false, .. } => Class::SettledCell,
        _ => Class::Cell,
    };
    match walk.verdict(class) {
        // The snap is keyed under the cell, so every capturer shares it
        // (docs/impl/image/sealing.md).
        Verdict::Snap => {
            let copy = copy_value(heap, region, content, walk)?;
            walk.visited.insert(key, copy);
            Ok(copy)
        }
        Verdict::Body => {
            let shell =
                build::capture_cell_with_traits(heap, Value::NIL, origin, traits.value(), region);
            reserve(walk, key, shell, &traits);
            let copy = copy_value(heap, region, content, walk)?;
            capture_store_with_rebind(heap, shell, copy);
            Ok(shell)
        }
        _ => {
            let what = match origin {
                CellOrigin::Compiled { name, .. } => {
                    let spelled = walk
                        .memo
                        .name(name)
                        .map(str::to_owned)
                        .unwrap_or_else(|| format!("#<symbol:{:#x}>", name.0));
                    format!("top-level {spelled} is assigned, so its capture cell is mutable state")
                }
                CellOrigin::Runtime => "a run-time CaptureCell is mutable state".to_string(),
            };
            Err(walk.policy.refused(class, what))
        }
    }
}

/// Enter a store's shell in the visited map before its contents are walked,
/// and record its traits slot when the receiving instance rebuilds it.
fn reserve(walk: &mut Walk, key: usize, shell: Value, traits: &Crossing) {
    walk.visited.insert(key, shell);
    if let Crossing::Reconstruct(ctor) = traits {
        walk.reconstruct_field(traits_field(shell), *ctor);
    }
}

/// The address of a store shell's traits slot. The layout probe measures the
/// variants an image writes, and no image writes a store yet, so the slot is
/// read off the shell itself.
fn traits_field(shell: Value) -> usize {
    // SAFETY: the shell was allocated by this walk a moment ago.
    match unsafe { deref(shell) } {
        HeapObject::LArrayMut { traits, .. }
        | HeapObject::LStringMut { traits, .. }
        | HeapObject::LBytesMut { traits, .. }
        | HeapObject::LSetMut { traits, .. }
        | HeapObject::LStructMut { traits, .. }
        | HeapObject::LBox { traits, .. }
        | HeapObject::CaptureCell { traits, .. } => traits as *const Value as usize,
        other => unreachable!("{:?} is no store shell", other.tag()),
    }
}

/// Copy each of `values` in order.
fn copy_all(
    heap: &mut FiberHeap,
    region: RuntimeRegion,
    values: &[Value],
    walk: &mut Walk,
) -> Result<Vec<Value>, ImageError> {
    values
        .iter()
        .map(|&v| copy_value(heap, region, v, walk))
        .collect()
}
