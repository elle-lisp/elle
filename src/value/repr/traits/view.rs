// audited: 2026-12-22
//! One read of a kind's contents, whichever form the value has.
//!
//! docs/impl/mutable.md
//! docs/types.md
//!
//! An immutable container holds a slice, an inline string holds its bytes in
//! the value, and a mutable twin holds a store behind a read guard. Each
//! function here hands a closure the contents of any of them, so the order and
//! the hash each state a kind's rule once. A member
//! and an entry are `Copy`, and each view hands them out by value, so two
//! views of two values yield one item type and compare as iterators.

use crate::value::heap::{deref, HeapObject};
use crate::value::types::TableKey;
use crate::value::Value;

/// The `f64` that places and hashes a number: its value, with `-0.0` read as
/// `0.0`, because `=` holds the two equal. A NaN keeps its bits, which adding
/// `0.0` to clear the sign would not promise.
pub(super) fn number_key(v: &Value) -> f64 {
    let f = v.as_number().expect("a value of the number kind");
    if f == 0.0 {
        0.0
    } else {
        f
    }
}

/// The bytes of a string of either form, an `@string`, bytes or `@bytes`.
pub(in crate::value::repr) fn with_bytes<R>(v: &Value, f: impl FnOnce(&[u8]) -> R) -> R {
    if let Some(bytes) = v.inline_bytes() {
        return f(bytes);
    }
    // SAFETY: the caller holds a value of the string or bytes kind, which is
    // a heap value when it is no inline string.
    match unsafe { deref(*v) } {
        HeapObject::LString { s, .. } => f(s.as_slice()),
        HeapObject::LBytes { data, .. } => f(data.as_slice()),
        HeapObject::LStringMut { data, .. } | HeapObject::LBytesMut { data, .. } => f(&data.read()),
        _ => unreachable!("with_bytes takes a string or bytes value"),
    }
}

/// The elements of an array or an `@array`.
pub(super) fn with_elements<R>(v: &Value, f: impl FnOnce(&[Value]) -> R) -> R {
    // SAFETY: the caller holds a value of the array kind, which is a heap
    // value.
    match unsafe { deref(*v) } {
        HeapObject::LArray { elements, .. } => f(elements.as_slice()),
        HeapObject::LArrayMut { data, .. } => f(&data.read()),
        _ => unreachable!("with_elements takes an array value"),
    }
}

/// The members of a set or an `@set`, in ascending order.
pub(super) fn with_members<R>(
    v: &Value,
    f: impl FnOnce(&mut dyn Iterator<Item = Value>) -> R,
) -> R {
    // SAFETY: the caller holds a value of the set kind, which is a heap value.
    match unsafe { deref(*v) } {
        HeapObject::LSet { data, .. } => f(&mut data.as_slice().iter().copied()),
        HeapObject::LSetMut { data, .. } => f(&mut data.read().iter().copied()),
        _ => unreachable!("with_members takes a set value"),
    }
}

/// The entries of a struct or an `@struct`, in ascending key order.
pub(super) fn with_entries<R>(
    v: &Value,
    f: impl FnOnce(&mut dyn Iterator<Item = (TableKey, Value)>) -> R,
) -> R {
    // SAFETY: the caller holds a value of the struct kind, which is a heap
    // value.
    match unsafe { deref(*v) } {
        HeapObject::LStruct { data, .. } => f(&mut data.as_slice().iter().copied()),
        HeapObject::LStructMut { data, .. } => f(&mut data.read().iter().map(|(k, v)| (*k, *v))),
        _ => unreachable!("with_entries takes a struct value"),
    }
}
