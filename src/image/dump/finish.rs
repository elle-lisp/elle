// audited: 2026-11-29
//! The finish pass: refuse an order that reads a carried slot, fill each reserved store, and settle an order that reads an address.
//!
//! docs/impl/send/walk.md
//!
//! The pass runs once every copy is complete, because a fill and a sort
//! compare copies, and a pair the walk reserved reads as nils until it is
//! filled. It settles the containers in the order their copies completed, so
//! a container nested in another settles first. A carried slot holds zeros
//! until the attach, so the pass names one by its address and never reads it.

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

/// What a container's order reads besides content, the gravest last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reads {
    /// Every member ranks by its own content.
    Content,
    /// A member ranks by address.
    Address,
    /// A member is, or holds, a carried slot.
    Carried,
}

/// The slots reserved for carried values, by address.
type Slots = HashSet<usize>;

/// Fill and settle every container the walk left, in the order it left them.
/// `carried` names every slot reserved for a carried value.
pub(super) fn finish(
    heap: &mut FiberHeap,
    pending: Vec<Settle>,
    policy: Policy,
    carried: &Slots,
) -> Result<(), ImageError> {
    for entry in pending {
        let seen = &mut HashSet::new();
        let (container, reads) = match &entry {
            Settle::Set { shell, members } => (*shell, any(members.iter().copied(), seen, carried)),
            Settle::Struct { shell, entries } => (
                *shell,
                any(entries.iter().map(|(k, _)| k.to_value()), seen, carried),
            ),
            Settle::Order(copy) => (*copy, order_reads(*copy, carried)),
        };
        if reads == Reads::Carried {
            return Err(policy.refused(
                Class::AddressOrder,
                format!(
                    "a {} whose order reads a carried slot, which holds nothing until the attach",
                    container.type_name()
                ),
            ));
        }
        match entry {
            Settle::Set { shell, members } => {
                for m in members {
                    set_add_with_incref(heap, shell, m);
                }
            }
            Settle::Struct { shell, entries } => {
                for (k, v) in entries {
                    struct_put_with_rebind(heap, shell, k, v);
                }
            }
            Settle::Order(_) => {}
        }
        settle_order(container, reads, policy)?;
    }
    Ok(())
}

/// Ask the policy about one container whose order reads an address. A filled
/// store is already in order, because each insertion compared the copies.
fn settle_order(container: Value, reads: Reads, policy: Policy) -> Result<(), ImageError> {
    let verdict = policy.verdict(Class::AddressOrder);
    if verdict == Verdict::Body || reads != Reads::Address {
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

/// What an immutable set's order reads through its members, or a struct's
/// through its keys.
fn order_reads(container: Value, carried: &Slots) -> Reads {
    let seen = &mut HashSet::new();
    // SAFETY: every container the walk leaves is a heap value it built.
    match unsafe { deref(container) } {
        HeapObject::LSet { data, .. } => any(data.iter().copied(), seen, carried),
        HeapObject::LStruct { data, .. } => {
            any(data.iter().map(|(k, _)| k.to_value()), seen, carried)
        }
        _ => Reads::Content,
    }
}

/// The gravest of what each of `vs` reads.
fn any(vs: impl Iterator<Item = Value>, seen: &mut HashSet<usize>, carried: &Slots) -> Reads {
    let mut most = Reads::Content;
    for v in vs {
        most = most.max(reads(v, seen, carried));
        if most == Reads::Carried {
            break;
        }
    }
    most
}

/// What comparing `v` reads: a carried slot, an address, or content alone.
/// A value reads what it holds through a value that compares by content.
/// `seen` stops a cycle through a store. A list's spine is a loop, so a long
/// list costs no stack.
fn reads(v: Value, seen: &mut HashSet<usize>, carried: &Slots) -> Reads {
    if !v.is_heap() || !seen.insert(v.payload as usize) {
        return Reads::Content;
    }
    if carried.contains(&(v.payload as usize)) {
        return Reads::Carried;
    }
    // SAFETY: `v` is a heap value of the sealed graph, and no carried slot.
    match unsafe { deref(v) } {
        HeapObject::LString { .. }
        | HeapObject::LStringMut { .. }
        | HeapObject::LBytes { .. }
        | HeapObject::LBytesMut { .. }
        | HeapObject::Float(_) => Reads::Content,
        HeapObject::Pair(pair) => {
            let mut pair: &Pair = pair;
            let mut most = Reads::Content;
            loop {
                most = most.max(reads(pair.first, seen, carried));
                if most == Reads::Carried {
                    return most;
                }
                // A carried slot's tag is never a pair's, so `as_pair` reads
                // no carried slot.
                match pair.rest.as_pair() {
                    Some(next) if seen.insert(pair.rest.payload as usize) => pair = next,
                    Some(_) => return most,
                    None => return most.max(reads(pair.rest, seen, carried)),
                }
            }
        }
        HeapObject::LArray { elements, .. } => any(elements.iter().copied(), seen, carried),
        HeapObject::LArrayMut { data, .. } => any(data.read().iter().copied(), seen, carried),
        HeapObject::LSet { data, .. } => any(data.iter().copied(), seen, carried),
        HeapObject::LSetMut { data, .. } => any(data.read().iter().copied(), seen, carried),
        HeapObject::LStruct { data, .. } => any(
            data.iter().flat_map(|(k, v)| [k.to_value(), *v]),
            seen,
            carried,
        ),
        HeapObject::LStructMut { data, .. } => any(
            data.read().iter().flat_map(|(k, v)| [k.to_value(), *v]),
            seen,
            carried,
        ),
        HeapObject::LBox { cell, .. } | HeapObject::CaptureCell { cell, .. } => {
            reads(cell.get(), seen, carried)
        }
        _ => Reads::Address,
    }
}
