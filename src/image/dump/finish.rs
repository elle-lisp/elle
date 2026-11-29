// audited: 2026-11-29
//! The finish pass: fill each reserved `@set` and `@struct`, then settle every set and struct whose order reads an address.
//!
//! docs/impl/send/walk.md
//!
//! The pass runs once every copy is complete, because a fill and a sort
//! compare copies, and a pair the walk reserved reads as nils until it is
//! filled. It settles the containers in the order their copies completed, so
//! a container nested in another settles first.

use std::collections::HashSet;

use crate::value::arena::{set_add_with_incref, struct_put_with_rebind};
use crate::value::fiberheap::FiberHeap;
use crate::value::heap::{deref, HeapObject, Pair};
use crate::value::{TableKey, Value};

use super::policy::{Class, Policy, Verdict};
use super::ImageError;

/// A set or struct the walk copied, left for the finish pass.
pub(super) enum Settle {
    /// A reserved `@set`, and the copies of its members.
    Set { shell: Value, members: Vec<Value> },
    /// A reserved `@struct`, and the copies of its entries.
    Struct {
        shell: Value,
        entries: Vec<(TableKey, Value)>,
    },
    /// The copy of an immutable set or struct, filled in the source's order.
    Order(Value),
}

/// Fill and settle every container the walk left, in the order it left them.
pub(super) fn finish(
    heap: &mut FiberHeap,
    pending: Vec<Settle>,
    policy: Policy,
) -> Result<(), ImageError> {
    for entry in pending {
        let container = match entry {
            Settle::Set { shell, members } => {
                for m in members {
                    set_add_with_incref(heap, shell, m);
                }
                shell
            }
            Settle::Struct { shell, entries } => {
                for (k, v) in entries {
                    struct_put_with_rebind(heap, shell, k, v);
                }
                shell
            }
            Settle::Order(copy) => copy,
        };
        settle_order(container, policy)?;
    }
    Ok(())
}

/// Ask the policy about one container whose order reads an address. A filled
/// store is already in order, because each insertion compared the copies.
fn settle_order(container: Value, policy: Policy) -> Result<(), ImageError> {
    let verdict = policy.verdict(Class::AddressOrder);
    if verdict == Verdict::Body || !order_reads_address(container) {
        return Ok(());
    }
    match verdict {
        Verdict::Sort => {
            sort_in_place(container);
            Ok(())
        }
        _ => Err(policy.refused(
            Class::AddressOrder,
            format!("a {} whose order reads an address", container.type_name()),
        )),
    }
}

/// Sort an immutable set's or struct's copy in place. The slice is scratch
/// memory only the walk has seen, and nothing has read its order yet.
fn sort_in_place(container: Value) {
    // SAFETY: the copy lies in the scratch region, and no reference into its
    // slice is live while the pass sorts it.
    match unsafe { deref(container) } {
        HeapObject::LSet { data, .. } => unsafe {
            std::slice::from_raw_parts_mut(data.as_ptr() as *mut Value, data.len()).sort();
        },
        HeapObject::LStruct { data, .. } => unsafe {
            std::slice::from_raw_parts_mut(data.as_ptr() as *mut (TableKey, Value), data.len())
                .sort_by_key(|entry| entry.0);
        },
        _ => {}
    }
}

/// Whether a set's order reads an address through a member, or a struct's
/// through a key.
fn order_reads_address(container: Value) -> bool {
    let seen = &mut HashSet::new();
    // SAFETY: every container the walk leaves is a heap value.
    match unsafe { deref(container) } {
        HeapObject::LSet { data, .. } => any(data.iter().copied(), seen),
        HeapObject::LSetMut { data, .. } => any(data.read().iter().copied(), seen),
        HeapObject::LStruct { data, .. } => any(data.iter().map(|(k, _)| k.to_value()), seen),
        HeapObject::LStructMut { data, .. } => {
            any(data.read().iter().map(|(k, _)| k.to_value()), seen)
        }
        _ => false,
    }
}

/// Whether any of `vs` ranks by address.
fn any(vs: impl Iterator<Item = Value>, seen: &mut HashSet<usize>) -> bool {
    for v in vs {
        if ranks_by_address(v, seen) {
            return true;
        }
    }
    false
}

/// Whether `v` ranks by address, or holds a value that does through a value
/// that compares by content. `seen` stops a cycle through a store. A list's
/// spine is a loop, so a long list costs no stack.
fn ranks_by_address(v: Value, seen: &mut HashSet<usize>) -> bool {
    if !v.is_heap() || !seen.insert(v.payload as usize) {
        return false;
    }
    // SAFETY: `v` is a heap value of the sealed graph.
    match unsafe { deref(v) } {
        HeapObject::LString { .. }
        | HeapObject::LStringMut { .. }
        | HeapObject::LBytes { .. }
        | HeapObject::LBytesMut { .. }
        | HeapObject::Float(_) => false,
        HeapObject::Pair(pair) => {
            let mut pair: &Pair = pair;
            loop {
                if ranks_by_address(pair.first, seen) {
                    return true;
                }
                match pair.rest.as_pair() {
                    Some(next) if seen.insert(pair.rest.payload as usize) => pair = next,
                    Some(_) => return false,
                    None => return ranks_by_address(pair.rest, seen),
                }
            }
        }
        HeapObject::LArray { elements, .. } => any(elements.iter().copied(), seen),
        HeapObject::LArrayMut { data, .. } => any(data.read().iter().copied(), seen),
        HeapObject::LSet { data, .. } => any(data.iter().copied(), seen),
        HeapObject::LSetMut { data, .. } => any(data.read().iter().copied(), seen),
        HeapObject::LStruct { data, .. } => {
            any(data.iter().flat_map(|(k, v)| [k.to_value(), *v]), seen)
        }
        HeapObject::LStructMut { data, .. } => any(
            data.read().iter().flat_map(|(k, v)| [k.to_value(), *v]),
            seen,
        ),
        HeapObject::LBox { cell, .. } | HeapObject::CaptureCell { cell, .. } => {
            ranks_by_address(cell.get(), seen)
        }
        _ => true,
    }
}
