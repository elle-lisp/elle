// audited: 2026-12-21
//! Structural equality, parameterized by relation.
//!
//! docs/types.md
//!
//! One traversal serves each relation below, so no two of them disagree
//! about structure — only about number leaves and mutability:
//!
//! - `Contents` — Rust `PartialEq`: no numeric coercion, floats compare by
//!   bit pattern (NaN is reflexive, -0.0 ≠ 0.0), and a container equals
//!   its mutable twin.
//! - `Identical` — the language `identical?`: `Contents` between heap
//!   objects of one kind, so a container is not its mutable twin, at any
//!   depth.
//! - `Numeric` — the language `=`: int/int exact, mixed int/float
//!   promotes to f64, floats follow IEEE 754 (NaN ≠ NaN, -0.0 = 0.0),
//!   at every depth. Compositional: `(= [a] [b])` ⇔ `(= a b)`. There is
//!   no pointer-identity shortcut — a value containing NaN is not `=`
//!   to anything, including itself.
//!
//! Key equivalence (Value::Hash, Value::Ord, TableKey) is a separate
//! relation: number-coercive like `Numeric` but NaN-reflexive like
//! `Contents`, so NaN-holding values stay findable in sets.
//!
//! ## Wrapper variants take their identity from the handle
//!
//! Most heap variants *are* the entity they hold — the slot is the value,
//! so the slot pointer is its identity. Three are wrappers around a handle
//! that outlives any single slot: `Fiber` (an `Rc`-backed `FiberHandle`),
//! `ThreadHandle` (the `Arc<Mutex<_>>` behind `result`), and `External`
//! (an `Rc<dyn Any>`).
//!
//! Two slots can name one such entity, because `with-traits` mints a fresh
//! wrapper over a clone of the same handle (`primitives/traits.rs`,
//! `clone_with_traits`). So these three compare, hash, and order by the
//! handle, never by the slot address. Keyed on the slot, `(with-traits f
//! tbl)` would be a different fiber from `f`, and every scheduler map keyed
//! on fibers (`waiters`, `completed`) would desync.
//!
//! These impls encode this relation and a map needs them to agree:
//! `PartialEq` here, `Hash` in `repr/traits.rs`, `Ord` in
//! `repr/traits/ord.rs`, and `TableKey` in `value/types/key.rs`, which answers
//! through the other three.

use super::traits::{stores_values, with_bytes, Kind};
use super::Value;
use crate::value::cycle;
use crate::value::heap::{deref, HeapObject, Pair};
use std::mem::discriminant;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Relation {
    /// Bit-pattern scalars, and a container equal to its mutable twin: Rust
    /// `PartialEq`.
    Contents,
    /// `Contents` between heap objects of one kind: `identical?`.
    Identical,
    /// The language `=`: coercive, IEEE 754, compositional.
    Numeric,
}

pub(crate) fn eq_with(a: &Value, b: &Value, rel: Relation) -> bool {
    // Two strings compare their bytes, whatever form each takes: inline, heap
    // or `@string` (docs/impl/inline.md). This comes before the immediate
    // path, which would call an inline string unequal to every heap string.
    // Under `Identical` a string is not its `@string` twin; an inline string
    // and a heap string are one kind.
    if Kind::of(a) == Kind::String && Kind::of(b) == Kind::String {
        if rel == Relation::Identical && a.is_string_mut() != b.is_string_mut() {
            return false;
        }
        return with_bytes(a, |x| with_bytes(b, |y| x == y));
    }

    // Immediates: compare tag+payload, except `=` compares numbers
    // numerically (int/int exact; mixed/float promotes to f64, IEEE).
    if !a.is_heap() && !b.is_heap() {
        if rel == Relation::Numeric && a.is_number() && b.is_number() {
            if let (Some(x), Some(y)) = (a.as_int(), b.as_int()) {
                return x == y;
            }
            return match (a.as_number(), b.as_number()) {
                (Some(x), Some(y)) => x == y,
                _ => false,
            };
        }
        return a.tag == b.tag && a.payload == b.payload;
    }

    // If one is heap and the other isn't, they're not equal.
    if a.is_heap() != b.is_heap() {
        return false;
    }

    // No pointer-identity fast path under `=`: a NaN anywhere inside makes
    // a value unequal even to itself.
    if rel != Relation::Numeric && a.payload == b.payload {
        return true;
    }

    // A cycle of values runs through a container that stores values, on each
    // side of every pair it meets, a pair with one immutable side included. A
    // pair met again is equal: the comparison that first met it decides.
    let _guard = if stores_values(a) || stores_values(b) {
        match cycle::cmp_enter(a.payload as usize, b.payload as usize) {
            Some(guard) => Some(guard),
            None => return true,
        }
    } else {
        None
    };

    // Both are heap values. A container equals its mutable twin when their
    // contents agree, under every relation but `Identical`.
    unsafe {
        let a_obj = deref(*a);
        let b_obj = deref(*b);
        if rel == Relation::Identical && discriminant(a_obj) != discriminant(b_obj) {
            return false;
        }

        match (a_obj, b_obj) {
            // Pair cells: recurse on first, iterate on rest (traits
            // intentionally excluded, like Pair::PartialEq).
            (HeapObject::Pair(c1), HeapObject::Pair(c2)) => pair_eq(c1, c2, rel),

            // Array: immutable × immutable
            (HeapObject::LArray { elements: a1, .. }, HeapObject::LArray { elements: a2, .. }) => {
                slice_eq(a1.as_slice(), a2.as_slice(), rel)
            }
            // Array × @array
            (HeapObject::LArray { elements: a1, .. }, HeapObject::LArrayMut { data: a2, .. })
            | (HeapObject::LArrayMut { data: a2, .. }, HeapObject::LArray { elements: a1, .. }) => {
                slice_eq(a1.as_slice(), &a2.read(), rel)
            }
            // @array × @array
            (HeapObject::LArrayMut { data: v1, .. }, HeapObject::LArrayMut { data: v2, .. }) => {
                slice_eq(&v1.read(), &v2.read(), rel)
            }

            // Struct: immutable × immutable (sorted Vec vs sorted Vec).
            // TableKey comparison is relation-independent: keys reject
            // floats, so the relations cannot disagree on them.
            (HeapObject::LStruct { data: s1, .. }, HeapObject::LStruct { data: s2, .. }) => {
                s1.len() == s2.len()
                    && s1
                        .iter()
                        .zip(s2.iter())
                        .all(|((k1, v1), (k2, v2))| k1 == k2 && eq_with(v1, v2, rel))
            }
            // Struct × @struct (sorted Vec vs BTreeMap)
            (HeapObject::LStruct { data: s1, .. }, HeapObject::LStructMut { data: s2, .. })
            | (HeapObject::LStructMut { data: s2, .. }, HeapObject::LStruct { data: s1, .. }) => {
                let read = s2.read();
                s1.len() == read.len()
                    && s1
                        .iter()
                        .all(|(k, v)| read.get(k).is_some_and(|v2| eq_with(v, &v2, rel)))
            }
            // @struct × @struct
            (HeapObject::LStructMut { data: t1, .. }, HeapObject::LStructMut { data: t2, .. }) => {
                let (m1, m2) = (t1.read(), t2.read());
                m1.len() == m2.len()
                    && m1
                        .iter()
                        .zip(m2.iter())
                        .all(|((k1, v1), (k2, v2))| k1 == k2 && eq_with(v1, v2, rel))
            }

            // Bytes: immutable × immutable
            (HeapObject::LBytes { data: b1, .. }, HeapObject::LBytes { data: b2, .. }) => b1 == b2,
            // Bytes × @bytes
            (HeapObject::LBytes { data: b1, .. }, HeapObject::LBytesMut { data: b2, .. })
            | (HeapObject::LBytesMut { data: b2, .. }, HeapObject::LBytes { data: b1, .. }) => {
                b1.as_slice() == &*b2.read()
            }
            // @bytes × @bytes
            (HeapObject::LBytesMut { data: b1, .. }, HeapObject::LBytesMut { data: b2, .. }) => {
                *b1.read() == *b2.read()
            }

            // Set: immutable × immutable. Sets are Ord-sorted, and Ord
            // agrees with both relations on element order (coercively
            // equal numbers are Ord-equal, so they cannot be adjacent
            // out of order), so positional zip is sound.
            (HeapObject::LSet { data: s1, .. }, HeapObject::LSet { data: s2, .. }) => {
                slice_eq(s1.as_slice(), s2.as_slice(), rel)
            }
            // Set × @set
            (HeapObject::LSet { data: s1, .. }, HeapObject::LSetMut { data: s2, .. })
            | (HeapObject::LSetMut { data: s2, .. }, HeapObject::LSet { data: s1, .. }) => {
                let read = s2.read();
                s1.len() == read.len()
                    && s1.iter().zip(read.iter()).all(|(x, y)| eq_with(x, y, rel))
            }
            // @set × @set
            (HeapObject::LSetMut { data: s1, .. }, HeapObject::LSetMut { data: s2, .. }) => {
                let (b1, b2) = (s1.read(), s2.read());
                b1.len() == b2.len() && b1.iter().zip(b2.iter()).all(|(x, y)| eq_with(x, y, rel))
            }

            // Closure comparison (compare by identity of the arena-resident
            // Closure: two closure Values are structurally equal iff they
            // point at the same HeapObject).
            (HeapObject::Closure { closure: c1, .. }, HeapObject::Closure { closure: c2, .. }) => {
                std::ptr::eq(c1, c2)
            }

            // Box comparison (compare contents)
            (HeapObject::LBox { cell: c1, .. }, HeapObject::LBox { cell: c2, .. })
            | (
                HeapObject::CaptureCell { cell: c1, .. },
                HeapObject::CaptureCell { cell: c2, .. },
            ) => eq_with(&c1.get(), &c2.get(), rel),

            // LibHandle comparison
            (HeapObject::LibHandle(h1), HeapObject::LibHandle(h2)) => h1 == h2,

            // ThreadHandle comparison: identity is the `Arc` backing
            // `result` (see the module doc, "Wrapper variants take their
            // identity from the handle"). Comparing slot pointers would
            // make the `with-traits` wrapper a distinct map key from the
            // thread it names.
            (
                HeapObject::ThreadHandle { handle: h1, .. },
                HeapObject::ThreadHandle { handle: h2, .. },
            ) => std::sync::Arc::ptr_eq(&h1.result, &h2.result),

            // Fiber comparison: identity is the `FiberHandle` id (see
            // the module doc, "Wrapper variants take their identity from
            // the handle"). Two slots wrapping clones of one handle are
            // the same fiber, so scheduler maps keyed on fibers
            // (`waiters`, `completed`) never desync.
            (HeapObject::Fiber { handle: h1, .. }, HeapObject::Fiber { handle: h2, .. }) => {
                h1.id() == h2.id()
            }

            // Syntax comparison: by identity, the address of the node the
            // object holds inline.
            (HeapObject::Syntax { syntax: s1, .. }, HeapObject::Syntax { syntax: s2, .. }) => {
                std::ptr::eq(s1, s2)
            }

            // FFI signature comparison (structural equality, skip CIF cache)
            (HeapObject::FFISignature(s1, _), HeapObject::FFISignature(s2, _)) => s1 == s2,

            // FFI type descriptor comparison (structural equality)
            (HeapObject::FFIType(t1), HeapObject::FFIType(t2)) => t1 == t2,

            // Managed pointer comparison (by identity, not address)
            (HeapObject::ManagedPointer { .. }, HeapObject::ManagedPointer { .. }) => {
                std::ptr::eq(a_obj as *const _, b_obj as *const _)
            }

            // External object comparison: identity is the `Rc<dyn Any>`
            // backing `data` — the same wrapper rule as Fiber and
            // ThreadHandle above.
            (HeapObject::External { obj: o1, .. }, HeapObject::External { obj: o2, .. }) => {
                std::rc::Rc::ptr_eq(&o1.data, &o2.data)
            }

            // Parameter and macro comparison (by identity — same heap object;
            // docs/macros/values.md)
            (HeapObject::Parameter { .. }, HeapObject::Parameter { .. })
            | (HeapObject::Macro { .. }, HeapObject::Macro { .. }) => {
                std::ptr::eq(a_obj as *const _, b_obj as *const _)
            }

            // Different types are not equal.
            _ => false,
        }
    }
}

/// Element-wise slice equality under `rel`.
fn slice_eq(a: &[Value], b: &[Value], rel: Relation) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| eq_with(x, y, rel))
}

/// Pair-chain equality: recurse on `first`, iterate on `rest` so long
/// proper lists don't recurse one Rust frame per element.
fn pair_eq(mut a: &Pair, mut b: &Pair, rel: Relation) -> bool {
    loop {
        if !eq_with(&a.first, &b.first, rel) {
            return false;
        }
        match (a.rest.as_pair(), b.rest.as_pair()) {
            (Some(p1), Some(p2)) => {
                a = p1;
                b = p2;
            }
            _ => return eq_with(&a.rest, &b.rest, rel),
        }
    }
}

#[cfg(test)]
mod tests;
