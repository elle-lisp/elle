// audited: 2026-12-21
//! What each relation of `eq_with` holds of a container and its mutable twin.
//!
//! docs/types.md

use super::{eq_with, Relation};
use crate::primitives::ctx::TestHeap;
use crate::value::Value;

fn ints() -> Vec<Value> {
    vec![Value::int(1), Value::int(2)]
}

/// Rust's `==` and the language `=` hold an array equal to its mutable twin,
/// at the top and one level down. `identical?` holds them apart at both.
///
/// The counter-factual: answering `identical?` by narrowing Rust's `==` would
/// change what every Rust comparison of two values means, so this test holds
/// `==` to the relation it had.
#[test]
fn only_identical_tells_an_array_from_its_mutable_twin() {
    let h = TestHeap::new();
    let frozen = h.ctx().array(ints());
    let thawed = h.ctx().array_mut(ints());
    let held = [
        (Relation::Contents, true),
        (Relation::Numeric, true),
        (Relation::Identical, false),
    ];
    for (rel, same) in held {
        assert_eq!(eq_with(&frozen, &thawed, rel), same);
        assert_eq!(eq_with(&thawed, &frozen, rel), same, "in either order");
        let outer = h.ctx().array(vec![frozen]);
        let twin = h.ctx().array(vec![thawed]);
        assert_eq!(eq_with(&outer, &twin, rel), same, "one level down");
    }
    assert!(frozen == thawed, "Rust's == is the Contents relation");
}

/// `identical?` holds two containers of one kind identical when they were
/// built apart, mutable or not, and a NaN identical to itself.
#[test]
fn identical_compares_contents_between_values_of_one_kind() {
    let h = TestHeap::new();
    let rel = Relation::Identical;
    assert!(eq_with(&h.ctx().array(ints()), &h.ctx().array(ints()), rel));
    assert!(eq_with(
        &h.ctx().array_mut(ints()),
        &h.ctx().array_mut(ints()),
        rel
    ));
    let nan = Value::float(f64::NAN);
    assert!(eq_with(&nan, &nan, rel));
    assert!(!eq_with(&Value::int(1), &Value::float(1.0), rel));
}

/// A string of 8 bytes or fewer is inline, a longer one is on the heap, and
/// an `@string` is always on the heap. `identical?` holds each string apart
/// from its `@string` twin; the other relations hold them equal.
///
/// The counter-factual: the string path of `eq_with` compares bytes before
/// it reads the relation, and so held both twins identical.
#[test]
fn only_identical_tells_a_string_from_its_mutable_twin() {
    let h = TestHeap::new();
    for text in ["ab", "abcdefghi"] {
        let frozen = h.ctx().string(text);
        let thawed = h.ctx().string_mut(text.to_string());
        for (rel, same) in [
            (Relation::Contents, true),
            (Relation::Numeric, true),
            (Relation::Identical, false),
        ] {
            assert_eq!(eq_with(&frozen, &thawed, rel), same, "{text}");
            assert_eq!(eq_with(&thawed, &frozen, rel), same, "{text}, reversed");
        }
        let again = h.ctx().string(text);
        assert!(eq_with(&frozen, &again, Relation::Identical), "{text}");
    }
}
