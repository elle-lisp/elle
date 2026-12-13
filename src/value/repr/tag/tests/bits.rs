// audited: 2026-12-12
//! The heap bit, the mutable bit and an inline string's length each make a tag only where the encoding allows it.
//!
//! docs/impl/values.md
//! docs/impl/inline.md

use super::*;

/// Every heap object but a float, which is never allocated.
const HEAP_OBJECTS: [HeapTag; 25] = [
    HeapTag::LString,
    HeapTag::LStringMut,
    HeapTag::LArray,
    HeapTag::LArrayMut,
    HeapTag::LStruct,
    HeapTag::LStructMut,
    HeapTag::LBytes,
    HeapTag::LBytesMut,
    HeapTag::LSet,
    HeapTag::LSetMut,
    HeapTag::Pair,
    HeapTag::Closure,
    HeapTag::LBox,
    HeapTag::CaptureCell,
    HeapTag::Fiber,
    HeapTag::Syntax,
    HeapTag::FFISignature,
    HeapTag::FFIType,
    HeapTag::LibHandle,
    HeapTag::ManagedPointer,
    HeapTag::External,
    HeapTag::Parameter,
    HeapTag::ThreadHandle,
    HeapTag::ClosureTemplate,
    HeapTag::Macro,
];

/// The tag of every immediate kind but the inline string.
const IMMEDIATES: [u64; 11] = [
    TAG_INT,
    TAG_FLOAT,
    TAG_NIL,
    TAG_TRUE,
    TAG_FALSE,
    TAG_EMPTY_LIST,
    TAG_SYMBOL,
    TAG_KEYWORD,
    TAG_UNDEFINED,
    TAG_CPOINTER,
    TAG_NATIVE_FN,
];

/// Every heap object stamps a tag with the heap bit, no immediate tag carries
/// it, and `is_heap` answers that bit alone over every well-formed tag.
///
/// The counter-factual: a heap test that compares a tag against the first heap
/// kind. An inline string holds its length above its kind, so that compare
/// reads an inline string as a pointer and dereferences its bytes.
#[test]
fn the_heap_bit_alone_says_a_value_is_on_the_heap() {
    for object in HEAP_OBJECTS {
        let tag = heap_value_tag(object);
        assert_ne!(tag & TAG_HEAP, 0, "{object:?} stamps the heap bit");
    }
    for tag in IMMEDIATES {
        assert_eq!(tag & TAG_HEAP, 0, "immediate tag {tag} carries no heap bit");
    }
    for tag in every_valid_tag() {
        let on_heap = tag & TAG_HEAP != 0;
        assert_eq!(with_tag(tag).is_heap(), on_heap, "is_heap at tag {tag:#x}");
    }
}

/// An inline string's tag is well formed up to 8 bytes, and names a string
/// that is not on the heap. Past 8 bytes, under the heap or the mutable bit,
/// or on another kind, the length bits make a malformed tag.
///
/// The counter-factual: a check that admits a length of 15, which the payload
/// cannot hold, so a read of that string runs past its value's 16 bytes.
#[test]
fn an_inline_string_tag_holds_eight_bytes_at_most() {
    for len in 0..16 {
        let tag = inline_tag(len);
        let value = with_tag(tag);
        let valid = len <= INLINE_MAX as u64;
        assert_eq!(
            value.malformed_reason().is_none(),
            valid,
            "an inline string of {len} bytes"
        );
        if valid {
            assert!(
                !value.is_heap(),
                "an inline string of {len} bytes is no heap value"
            );
            assert!(
                value.is_string(),
                "an inline string of {len} bytes is a string"
            );
            assert!(
                !value.is_string_mut(),
                "an inline string of {len} bytes is immutable"
            );
            assert!(
                TagTest::STRING.matches(tag),
                "the string test passes {len} bytes"
            );
            assert_eq!(value.tag_name(), "string");
            assert_eq!(value.type_name(), "string");
        }
        if len > 0 {
            for bits in [TAG_HEAP, TAG_MUTABLE, TAG_HEAP | TAG_MUTABLE] {
                assert!(
                    with_tag(tag | bits).malformed_reason().is_some(),
                    "a length of {len} under bits {bits:#x}"
                );
            }
        }
    }
    for kind in every_kind().filter(|&kind| kind != TAG_STRING_INLINE) {
        assert!(
            with_tag(kind | (1 << TAG_LEN_SHIFT))
                .malformed_reason()
                .is_some(),
            "kind {kind} with a length"
        );
    }
}

/// A mutable tag without the heap bit is malformed. An inline value has no
/// identity, so nothing can write to it.
///
/// The counter-factual: an `@string` tag that carries no heap bit, which a
/// heap test then reads as an inline string and never dereferences.
#[test]
fn the_mutable_bit_needs_the_heap_bit() {
    for twin in TWIN_KINDS {
        let tag = (twin & !TAG_HEAP) | TAG_MUTABLE;
        assert!(
            with_tag(tag).malformed_reason().is_some(),
            "the mutable bit without the heap bit at {tag:#x}"
        );
    }
}
