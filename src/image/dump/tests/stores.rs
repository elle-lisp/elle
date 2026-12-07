// audited: 2026-12-07
//! The policy rows for data, mutable stores and capture cells, sealed under every column.
//!
//! docs/impl/send.md
//! docs/impl/send/walk.md
//! docs/impl/image/sealing.md

use std::collections::{BTreeMap, BTreeSet};

use super::seal::*;
use super::*;
use crate::value::build;
use crate::value::heap::{CellOrigin, TableKey};
use crate::value::SymbolId;

// The plan's counter-factual. One function answers every column, so the same
// `@array` is refused by one column and admitted by another, and the walk
// that copies it is the one walk.
#[test]
fn boot_refuses_the_array_move_admits() {
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    let array = build::array_mut(&mut heap, [Value::int(1)], region);
    refuses(&mut heap, array, BOOT, "LArrayMut");
    let copy = admits(&mut heap, array, MOVE);
    assert_eq!(copy, array, "the moved copy reads back different");
}

// Immutable data, a parameter the boot made and a closure are body in every
// column.
#[test]
fn immutable_data_crosses_every_column() {
    let boot_id = booted_mark() - 1;
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    let text = build::string(&mut heap, "two", region);
    let inner = build::array(&mut heap, [Value::int(3), Value::keyword("four")], region);
    let list = build::list(&mut heap, vec![Value::int(1), text, inner], region);
    let param = heap.alloc_in_region(
        HeapObject::Parameter {
            id: boot_id,
            default: Value::int(4),
            traits: Value::NIL,
        },
        region,
    );
    let f = closure(&mut heap, region, named("data-closure"), &[text]);
    let root = build::array(&mut heap, [list, param, f], region);
    for policy in EVERY {
        let got = elements(admits(&mut heap, root, policy));
        assert_eq!(got[0], list, "the {} copy of a list differs", word(policy));
        let HeapObject::Parameter { id, default, .. } = (unsafe { deref(got[1]) }) else {
            panic!("the {} copy of a parameter is not one", word(policy));
        };
        assert_eq!((*id, *default), (boot_id, Value::int(4)));
        let c = got[2].as_closure().expect("the copy of a closure is one");
        assert_eq!(c.template.name(), Some("data-closure"));
        assert_eq!(c.env.as_slice(), &[text], "the env differs");
    }
}

/// One of every mutable variant, each built with content, and the name its
/// refusal gives it.
fn every_store(heap: &mut FiberHeap) -> Vec<(Value, &'static str)> {
    let region = heap.new_runtime_region();
    let text = build::string(heap, "x", region);
    let members: BTreeSet<Value> = [Value::int(1), Value::int(2)].into();
    let entries: BTreeMap<TableKey, Value> = [(TableKey::keyword("a"), text)].into();
    vec![
        (
            build::array_mut(heap, [Value::int(1), text], region),
            "LArrayMut",
        ),
        (
            build::string_mut(heap, "abc".to_string(), region),
            "LStringMut",
        ),
        (build::bytes_mut(heap, vec![1, 2], region), "LBytesMut"),
        (build::set_mut(heap, members, region), "LSetMut"),
        (build::struct_mut_from(heap, entries, region), "LStructMut"),
        (build::lbox(heap, Value::int(7), region), "LBox"),
    ]
}

// A mutable store is refused by boot, by an environment without its opt-in,
// and by bytes, whose image writes no store yet. It is body under the opt-in
// and a move: a new store of its own variant whose contents read back equal.
#[test]
fn a_mutable_store_is_body_wherever_the_column_admits_it() {
    let mut heap = traited_heap();
    for (store, variant) in every_store(&mut heap) {
        for policy in [BOOT, ENV, BYTES] {
            refuses(&mut heap, store, policy, variant);
        }
        for policy in [OPT_IN, MOVE] {
            let copy = admits(&mut heap, store, policy);
            assert_eq!(
                copy.to_bits().0,
                store.to_bits().0,
                "{variant} changed variant"
            );
            assert_eq!(
                copy,
                store,
                "the {} copy of {variant} differs",
                word(policy)
            );
        }
    }
}

/// A compiled capture cell for the binding `name`, holding `content`.
fn compiled_cell(heap: &mut FiberHeap, name: &str, mutated: bool, content: Value) -> Value {
    let region = heap.new_runtime_region();
    let origin = CellOrigin::Compiled {
        name: SymbolId::of(name),
        mutated,
    };
    build::capture_cell(heap, content, origin, region)
}

/// The content and the origin of a capture cell.
fn cell_of(v: Value) -> (Value, CellOrigin) {
    let HeapObject::CaptureCell { cell, origin, .. } = (unsafe { deref(v) }) else {
        panic!("the copy is not a capture cell");
    };
    (cell.get(), *origin)
}

// A cell no code assigns snaps wherever an image is written, for boot, an
// environment or bytes. It crosses as a cell where a send moves it: a move
// can meet a cell its letrec has not filled yet.
#[test]
fn a_settled_cell_snaps_for_an_image_and_stays_a_cell_for_a_move() {
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    let text = build::string(&mut heap, "settled", region);
    let cell = compiled_cell(&mut heap, "settled", false, text);
    for policy in [BOOT, ENV, OPT_IN, BYTES] {
        let copy = admits(&mut heap, cell, policy);
        assert!(!copy.is_capture_cell(), "{} kept the cell", word(policy));
        assert_eq!(copy, text, "the {} snap is not the content", word(policy));
    }
    let (content, origin) = cell_of(admits(&mut heap, cell, MOVE));
    assert_eq!(content, text, "the moved cell lost its content");
    assert_eq!(origin, cell_of(cell).1, "the moved cell changed origin");
}

// Every other cell is mutable state: refused by boot, by an environment
// without its opt-in and by bytes, and a cell, origin unchanged, under the
// opt-in and a move.
#[test]
fn any_other_cell_is_a_cell_wherever_the_column_admits_it() {
    let mut heap = traited_heap();
    let region = heap.new_runtime_region();
    let runtime = build::capture_cell(&mut heap, Value::int(5), CellOrigin::Runtime, region);
    let assigned = compiled_cell(&mut heap, "counter", true, Value::int(6));
    // A refusal spells the binding through the memo, so the memo must know it.
    let mut memo = SymbolTable::new();
    memo.intern("counter");
    for (cell, named) in [(runtime, "CaptureCell"), (assigned, "counter")] {
        for policy in [BOOT, ENV, BYTES] {
            refuses_in(&mut heap, &memo, cell, policy, named);
        }
        for policy in [OPT_IN, MOVE] {
            let (content, origin) = cell_of(admits(&mut heap, cell, policy));
            assert_eq!(
                (content, origin),
                cell_of(cell),
                "the {} cell differs",
                word(policy)
            );
        }
    }
}
