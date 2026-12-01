// audited: 2026-11-30
//! The bytes column's two parameter rows: an id below the mark the first boot left crosses, and one at the mark does not.
//!
//! docs/impl/send/bytes.md
//! docs/impl/send.md

use super::seal::*;
use super::*;

/// A parameter of id `id` with an integer default, in a fresh region.
fn parameter(heap: &mut FiberHeap, id: u32) -> Value {
    let region = heap.new_runtime_region();
    heap.alloc_in_region(
        HeapObject::Parameter {
            id,
            default: Value::int(1),
            traits: Value::NIL,
        },
        region,
    )
}

/// The id of a parameter's copy.
fn id_of(v: Value) -> u32 {
    let HeapObject::Parameter { id, .. } = (unsafe { deref(v) }) else {
        panic!("the copy is not a parameter");
    };
    *id
}

// A parameter below the mark is one every boot of this binary makes under
// that id, so every column copies it with the id unchanged. The
// counter-factual: a bytes column that refused every parameter would pass
// the pin below on its own.
#[test]
fn a_parameter_below_the_mark_crosses_every_column() {
    let id = booted_mark() - 1;
    let mut heap = traited_heap();
    let p = parameter(&mut heap, id);
    for policy in EVERY {
        let copy = admits(&mut heap, p, policy);
        assert_eq!(id_of(copy), id, "the {} copy changed the id", word(policy));
    }
}

// A parameter at the mark was made after boot, so its id means something only
// in this process. Bytes refuse it, and a move, which stays in this process,
// copies it.
#[test]
fn a_parameter_at_the_mark_crosses_a_move_and_not_bytes() {
    let id = booted_mark();
    let mut heap = traited_heap();
    let p = parameter(&mut heap, id);
    refuses(&mut heap, p, BYTES, "parameter");
    for policy in [BOOT, ENV, OPT_IN, MOVE] {
        let copy = admits(&mut heap, p, policy);
        assert_eq!(id_of(copy), id, "the {} copy changed the id", word(policy));
    }
}
