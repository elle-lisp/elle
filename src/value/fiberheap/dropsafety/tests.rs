// audited: 2026-11-29
//! Each heap tag's answer to whether its free runs a destructor or a cascade scan.
//!
//! docs/impl/mutable.md
//! docs/impl/region/model.md

use super::*;

// A store in region pages needs no drop. The free scans its shell, found on
// the reference list.
#[test]
fn each_tag_decides_drop_and_cascade() {
    assert!(!needs_drop(HeapTag::Pair));
    assert!(!needs_drop(HeapTag::Float));
    assert!(!needs_drop(HeapTag::LibHandle));
    assert!(!needs_drop(HeapTag::ManagedPointer));
    assert!(!needs_drop(HeapTag::Parameter));
    assert!(!needs_drop(HeapTag::LStringMut));
    assert!(!needs_drop(HeapTag::LBytesMut));
    assert!(!needs_drop(HeapTag::LArrayMut));
    assert!(!needs_drop(HeapTag::LBox));
    assert!(!needs_drop(HeapTag::CaptureCell));
    assert!(!needs_drop(HeapTag::LSetMut));
    assert!(!needs_drop(HeapTag::LStructMut));
    assert!(holds_value_refs(HeapTag::LStringMut));
    assert!(holds_value_refs(HeapTag::LBytesMut));
    assert!(holds_value_refs(HeapTag::LArrayMut));
    assert!(holds_value_refs(HeapTag::LBox));
    assert!(holds_value_refs(HeapTag::CaptureCell));
    assert!(holds_value_refs(HeapTag::LSetMut));
    assert!(holds_value_refs(HeapTag::LStructMut));

    assert!(needs_drop(HeapTag::LString));
    assert!(needs_drop(HeapTag::LStruct));
    assert!(needs_drop(HeapTag::Closure));
    assert!(needs_drop(HeapTag::LArray));
    assert!(needs_drop(HeapTag::LBytes));
    assert!(needs_drop(HeapTag::Syntax));
    assert!(needs_drop(HeapTag::Fiber));
    assert!(needs_drop(HeapTag::ThreadHandle));
    assert!(needs_drop(HeapTag::FFISignature));
    assert!(needs_drop(HeapTag::FFIType));
    assert!(needs_drop(HeapTag::External));
    assert!(needs_drop(HeapTag::LSet));
}

// A parcel runs no destructor, so a detach asks which variants own memory
// outside the pages. `needs_drop` cannot answer: a string needs a drop and owns
// nothing outside its pages.
#[test]
fn five_tags_own_memory_outside_their_pages() {
    let outside = [
        HeapTag::External,
        HeapTag::Fiber,
        HeapTag::ThreadHandle,
        HeapTag::FFISignature,
        HeapTag::FFIType,
    ];
    for tag in outside {
        assert!(owns_outside_pages(tag), "{tag:?} owns nothing outside");
    }
    let inside = [
        HeapTag::Pair,
        HeapTag::LString,
        HeapTag::LStruct,
        HeapTag::Closure,
        HeapTag::LArray,
        HeapTag::LBytes,
        HeapTag::LSet,
        HeapTag::Syntax,
        HeapTag::Parameter,
        HeapTag::ClosureTemplate,
        HeapTag::LArrayMut,
        HeapTag::LSetMut,
        HeapTag::LBox,
        HeapTag::CaptureCell,
    ];
    for tag in inside {
        assert!(!owns_outside_pages(tag), "{tag:?} owns something outside");
    }
}
