// audited: 2026-12-24
//! The heap-object read-back: whether a variant rebuilt from its canonical
//! bytes kept every field its extents carry.
//!
//! docs/impl/image/format.md

use crate::value::heap::HeapObject;
use crate::value::macroval::Macro;

/// Whether `rebuilt` kept every field of `original` that the variant's
/// extents carry. A pair of different variants is never intact.
pub(super) fn fields_intact(original: &HeapObject, rebuilt: &HeapObject) -> bool {
    let slice = |a: (*const u8, usize), b: (*const u8, usize)| a == b;
    match (original, rebuilt) {
        (
            HeapObject::LString {
                s: a,
                graphemes: ga,
                ..
            },
            HeapObject::LString {
                s: b,
                graphemes: gb,
                ..
            },
        ) => {
            slice((a.as_ptr(), a.len()), (b.as_ptr(), b.len()))
                && ga.count(a.len()) == gb.count(b.len())
        }
        (HeapObject::LBytes { data: a, .. }, HeapObject::LBytes { data: b, .. }) => {
            slice((a.as_ptr(), a.len()), (b.as_ptr(), b.len()))
        }
        (HeapObject::LArray { elements: a, .. }, HeapObject::LArray { elements: b, .. }) => slice(
            (a.as_ptr() as *const u8, a.len()),
            (b.as_ptr() as *const u8, b.len()),
        ),
        (HeapObject::LSet { data: a, .. }, HeapObject::LSet { data: b, .. }) => slice(
            (a.as_ptr() as *const u8, a.len()),
            (b.as_ptr() as *const u8, b.len()),
        ),
        (HeapObject::LStruct { data: a, .. }, HeapObject::LStruct { data: b, .. }) => slice(
            (a.as_ptr() as *const u8, a.len()),
            (b.as_ptr() as *const u8, b.len()),
        ),
        // Only `traits`, because that is all this variant's extents
        // carry; the node's own read-back is the kind probe's.
        (HeapObject::Syntax { traits: a, .. }, HeapObject::Syntax { traits: b, .. }) => a == b,
        (HeapObject::Pair(a), HeapObject::Pair(b)) => {
            a.first == b.first && a.rest == b.rest && a.traits == b.traits
        }
        (
            HeapObject::Parameter {
                id: ia,
                default: da,
                traits: ta,
            },
            HeapObject::Parameter {
                id: ib,
                default: db,
                traits: tb,
            },
        ) => ia == ib && da == db && ta == tb,
        (HeapObject::Float(a), HeapObject::Float(b)) => a.to_bits() == b.to_bits(),
        // Compared as raw words and header fields: a probe exemplar's
        // template names no object, so nothing behind it can be compared.
        (
            HeapObject::Closure {
                closure: a,
                traits: ta,
            },
            HeapObject::Closure {
                closure: b,
                traits: tb,
            },
        ) => {
            let (av, bv) = (a.template.value(), b.template.value());
            av.bit_identical(bv)
                && a.env.as_ptr() == b.env.as_ptr()
                && a.env.len() == b.env.len()
                && a.squelch_mask == b.squelch_mask
                && ta == tb
        }
        (HeapObject::ClosureTemplate(a), HeapObject::ClosureTemplate(b)) => {
            a.payload_slice().as_ptr() == b.payload_slice().as_ptr()
                && a.payload_slice().len() == b.payload_slice().len()
        }
        // Compared as raw words, for the reason a closure's template is.
        (HeapObject::Macro { mac: a, traits: ta }, HeapObject::Macro { mac: b, traits: tb }) => {
            let words = |m: &Macro| m.values().map(|v| v.to_bits());
            words(a) == words(b) && ta == tb
        }
        _ => false,
    }
}
