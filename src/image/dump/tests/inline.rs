// audited: 2026-12-12
//! An inline string crosses an image as the immediate it is: in a slot, as a struct key, and as the root.
//!
//! docs/impl/inline.md
//! docs/impl/send/walk.md

use super::*;
use crate::value::build;
use crate::value::types::TableKey;

/// Inline strings and a heap string cross in an array's slots and as a
/// struct's key, and each reads back with its bytes.
///
/// The counter-factual: the walk's arm for an immediate, which refuses every
/// tag it does not name, so the dump of any graph holding a short string fails.
#[test]
fn inline_strings_cross_in_a_slot_and_as_a_key() {
    let (_dst, hydrated) = round_trip(
        |heap, arena| {
            let region = arena.region();
            let key = build::string(heap, "k", region);
            let entries = std::collections::BTreeMap::from([(
                TableKey::from_value(&key).unwrap(),
                Value::int(1),
            )]);
            let table = build::struct_from(heap, entries, region);
            let items = [
                build::string(heap, "ab", region),
                build::string(heap, "", region),
                build::string(heap, "a string past eight bytes", region),
                table,
            ];
            build::array(heap, items, region)
        },
        "inline-slots",
    );
    let items = hydrated.root.as_array().expect("an array");
    assert_eq!(items[0].as_str(), Some("ab"));
    assert_eq!(items[1].as_str(), Some(""));
    assert_eq!(items[2].as_str(), Some("a string past eight bytes"));
    let entries = items[3].as_struct().expect("a struct");
    assert_eq!(entries[0].0.as_str(), Some("k"), "the key reads back");
    assert_eq!(entries[0].1, Value::int(1));
}

/// A graph that is one inline string has an immediate root and no pages.
///
/// The counter-factual: a root header that takes every string for a heap
/// root, which points the root's payload at an offset into pages that are
/// not there.
#[test]
fn an_inline_string_crosses_as_the_root() {
    let (_dst, hydrated) = round_trip(
        |heap, arena| build::string(heap, "root", arena.region()),
        "inline-root",
    );
    assert_eq!(hydrated.root.as_str(), Some("root"));
}
