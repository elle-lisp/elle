// audited: 2026-12-07
//! `deref` checks that a Value's tag agrees with the heap object it points at.
//!
//! docs/regions.md
//!
//! The two disagree when an allocation was freed and its address was handed to
//! a different variant, so this check is the runtime's nearest thing to a
//! use-after-free detector at the point of the read.

use super::*;

#[test]
fn deref_accepts_consistent_tag_and_object() {
    // Sanity: a Value constructed via the safe constructor has
    // matching tag/object — deref does not panic.
    let heap_ptr = crate::value::arena::leaked_test_heap();
    let heap = unsafe { &mut *heap_ptr };
    let (val, _rid) =
        alloc_in_fresh_region(heap, HeapObject::Pair(Pair::new(Value::NIL, Value::NIL)));
    let obj = unsafe { deref(val) };
    assert!(matches!(obj, HeapObject::Pair(_)));
}

// The check is `#[cfg(debug_assertions)]`, so a release build reads the
// mismatched value and returns it. The test has to go where the check goes.
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "tag/object mismatch")]
fn deref_panics_on_tag_object_mismatch() {
    // A Value whose tag disagrees with the heap object's discriminant: a
    // freed allocation whose address went to another variant, while the
    // stale Value still carries the first tag.
    //
    // The counter-factual: without the check, `type_name` reads the object
    // and answers "@struct" while `is_struct_mut` reads the tag and answers
    // false. The two disagree far from the read that went wrong.
    let heap_ptr = crate::value::arena::leaked_test_heap();
    let heap = unsafe { &mut *heap_ptr };
    let (good, _rid) =
        alloc_in_fresh_region(heap, HeapObject::Pair(Pair::new(Value::NIL, Value::NIL)));
    // Swap the tag for an immutable struct's, the symptom from telemetry,
    // to induce the mismatch.
    let struct_tag = crate::value::repr::tag::heap_value_tag(crate::value::heap::HeapTag::LStruct);
    let bad = Value::from_bits(struct_tag, good.payload);
    let _ = unsafe { deref(bad) };
}
