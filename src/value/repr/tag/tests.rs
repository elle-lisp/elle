// audited: 2026-12-12
//! Each tag test, each heap object's tag and a value's two words agree with the predicates that read a tag.
//!
//! docs/impl/values.md

use super::*;
use crate::value::repr::tag_type_name;

/// A predicate that reads a value's tag alone.
type Predicate = fn(&Value) -> bool;

/// Every value the low byte of a tag can hold, which spans every kind and
/// more that name none.
fn every_kind() -> std::ops::RangeInclusive<u64> {
    0..=0xFF
}

/// Every tag a value carries, and more that none does: each kind, with and
/// without the heap bit and the mutable bit, under every value of the length
/// bits.
fn every_tag() -> impl Iterator<Item = u64> {
    every_kind().flat_map(|kind| {
        [0, TAG_HEAP].into_iter().flat_map(move |heap| {
            [0, TAG_MUTABLE].into_iter().flat_map(move |mutable| {
                (0..16).map(move |len| kind | heap | mutable | (len << TAG_LEN_SHIFT))
            })
        })
    })
}

/// Every tag a value carries: the well-formed ones among [`every_tag`].
fn every_valid_tag() -> impl Iterator<Item = u64> {
    every_tag().filter(|&tag| with_tag(tag).malformed_reason().is_none())
}

/// The tag of an inline string `len` bytes long.
fn inline_tag(len: u64) -> u64 {
    TAG_STRING_INLINE | (len << TAG_LEN_SHIFT)
}

/// The tags of the kinds that have a mutable twin.
const TWIN_KINDS: [u64; 5] = [TAG_STRING, TAG_ARRAY, TAG_STRUCT, TAG_BYTES, TAG_SET];

/// A value with tag `tag` over a payload no predicate reads.
fn with_tag(tag: u64) -> Value {
    Value::from_heap_ptr(0x1000 as *const (), tag)
}

/// Whether `tag` passes `test` as emitted code evaluates it: one masked
/// compare per pair, joined by an or.
fn emitted(test: TagTest, tag: u64) -> bool {
    test.pairs().iter().any(|pair| tag & pair.mask == pair.bits)
}

/// Each tag test passes exactly the well-formed tags its predicate accepts,
/// both as Rust evaluates it and as emitted code does.
///
/// The counter-factual: an `IsString` that compared one tag would pass a
/// string and fail an @string or an inline string. The interpreter's `string?`
/// answers true for all three, so a compiled tier and the interpreter would
/// disagree on the other two.
#[test]
fn each_tag_test_passes_the_tags_its_predicate_accepts() {
    let tests: [(&str, TagTest, Predicate); 8] = [
        ("STRING", TagTest::STRING, |v| {
            v.is_string() || v.is_string_mut()
        }),
        ("BYTES", TagTest::BYTES, |v| {
            v.is_bytes() || v.is_bytes_mut()
        }),
        ("ARRAY", TagTest::ARRAY, Value::is_array),
        ("ARRAY_MUT", TagTest::ARRAY_MUT, Value::is_array_mut),
        ("STRUCT", TagTest::STRUCT, Value::is_struct),
        ("STRUCT_MUT", TagTest::STRUCT_MUT, Value::is_struct_mut),
        ("SET", TagTest::SET, Value::is_set),
        ("SET_MUT", TagTest::SET_MUT, Value::is_set_mut),
    ];
    for (name, test, predicate) in tests {
        for tag in every_valid_tag() {
            let expected = predicate(&with_tag(tag));
            assert_eq!(test.matches(tag), expected, "{name}.matches at tag {tag}");
            assert_eq!(emitted(test, tag), expected, "{name} emitted at tag {tag}");
        }
    }
}

/// A test that takes both twins of a kind is one masked compare.
///
/// The counter-factual: two exact compares, one per twin, which pass the same
/// tags and cost emitted code a second compare on every call.
#[test]
fn a_test_of_both_twins_is_one_compare() {
    for (name, test) in [("STRING", TagTest::STRING), ("BYTES", TagTest::BYTES)] {
        assert_eq!(test.pairs().len(), 1, "{name}");
    }
}

/// Each mutable twin's tag is its kind's tag with the mutable bit set, and
/// that tag names the twin's type.
///
/// The counter-factual: a twin with a tag of its own, which a test of both
/// twins has to compare apart.
#[test]
fn each_mutable_twin_is_its_kind_with_the_mutable_bit() {
    let twins = [
        (HeapTag::LString, HeapTag::LStringMut, "@string"),
        (HeapTag::LArray, HeapTag::LArrayMut, "@array"),
        (HeapTag::LStruct, HeapTag::LStructMut, "@struct"),
        (HeapTag::LBytes, HeapTag::LBytesMut, "@bytes"),
        (HeapTag::LSet, HeapTag::LSetMut, "@set"),
    ];
    for (kind, twin, name) in twins {
        let tag = heap_value_tag(kind);
        assert_eq!(tag & TAG_MUTABLE, 0, "{kind:?} carries no mutable bit");
        assert_eq!(
            heap_value_tag(twin),
            tag | TAG_MUTABLE,
            "{twin:?} is {kind:?} with the mutable bit"
        );
        let value = with_tag(tag | TAG_MUTABLE);
        assert_eq!(value.malformed_reason(), None, "{name}");
        assert_eq!(value.tag_name(), name);
        assert_eq!(value.type_name(), name);
    }
}

/// The mutable bit makes a tag only on a heap kind with a mutable twin. On
/// any other kind the tag is malformed, and names no type.
///
/// The counter-factual: a box, which is mutable, stamped with the bit. Its
/// tag would then name a type no predicate accepts.
#[test]
fn only_a_kind_with_a_twin_takes_the_mutable_bit() {
    for kind in every_kind() {
        let tag = kind | TAG_HEAP | TAG_MUTABLE;
        let twin = TWIN_KINDS.contains(&(kind | TAG_HEAP));
        let value = with_tag(tag);
        assert_eq!(
            value.malformed_reason().is_none(),
            twin,
            "kind {kind} with the mutable bit"
        );
        assert_eq!(
            tag_type_name(tag).is_some(),
            twin,
            "kind {kind} with the mutable bit"
        );
    }
}

/// Each heap object stamps a heap tag that the predicate for its type
/// accepts.
#[test]
fn each_heap_object_stamps_the_tag_its_predicate_accepts() {
    let objects: [(HeapTag, Predicate); 24] = [
        (HeapTag::LString, Value::is_string),
        (HeapTag::LStringMut, Value::is_string_mut),
        (HeapTag::LArray, Value::is_array),
        (HeapTag::LArrayMut, Value::is_array_mut),
        (HeapTag::LStruct, Value::is_struct),
        (HeapTag::LStructMut, Value::is_struct_mut),
        (HeapTag::LBytes, Value::is_bytes),
        (HeapTag::LBytesMut, Value::is_bytes_mut),
        (HeapTag::LSet, Value::is_set),
        (HeapTag::LSetMut, Value::is_set_mut),
        (HeapTag::Pair, Value::is_pair),
        (HeapTag::Closure, Value::is_closure),
        (HeapTag::LBox, Value::is_lbox),
        (HeapTag::CaptureCell, Value::is_capture_cell),
        (HeapTag::Fiber, Value::is_fiber),
        (HeapTag::Syntax, Value::is_syntax),
        (HeapTag::FFISignature, Value::is_ffi_sig),
        (HeapTag::FFIType, Value::is_ffi_type),
        (HeapTag::LibHandle, Value::is_lib_handle),
        (HeapTag::ManagedPointer, Value::is_managed_pointer),
        (HeapTag::External, Value::is_external),
        (HeapTag::Parameter, Value::is_parameter),
        (HeapTag::ThreadHandle, Value::is_thread),
        (HeapTag::Macro, Value::is_macro),
    ];
    for (object, predicate) in objects {
        let value = with_tag(heap_value_tag(object));
        assert!(value.is_heap(), "{object:?} stamps a heap tag");
        assert!(predicate(&value), "{object:?} stamps its own type's tag");
    }
    let template = with_tag(heap_value_tag(HeapTag::ClosureTemplate));
    assert!(template.is_heap(), "a closure template stamps a heap tag");
    assert_eq!(template.tag_name(), "template");
}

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

/// The encoding names every tag a value can carry, each once, with the name
/// its tag answers, and names no other tag.
///
/// The counter-factual: an encoding built from a hand list, or from a walk
/// of the kinds alone, which a new tag, a renumbered twin or an inline length
/// leaves behind. The image fingerprint then stays the same across a change
/// that misreads every stored value.
#[test]
fn the_encoding_names_every_tag_a_value_carries() {
    let encoding = tag_encoding();
    let parts: Vec<&str> = encoding.split(',').collect();
    let valid: Vec<u64> = every_valid_tag().collect();
    for &tag in &valid {
        let want = format!("{}={tag}", with_tag(tag).tag_name());
        assert_eq!(
            parts.iter().filter(|&&part| part == want).count(),
            1,
            "{want} in {encoding}"
        );
    }
    assert_eq!(parts.len(), valid.len(), "{encoding}");
}

/// A value carried as its two words comes back as the same value, immediate
/// and heap alike.
#[test]
fn a_value_crosses_as_its_two_words() {
    let values = [
        Value::int(-5),
        Value::float(f64::NAN),
        Value::NIL,
        Value::TRUE,
        Value::EMPTY_LIST,
        Value::keyword("a-key"),
        Value::symbol(crate::value::SymbolId::of("a-symbol")),
        with_tag(heap_value_tag(HeapTag::LString)),
        with_tag(heap_value_tag(HeapTag::LArrayMut)),
    ];
    // The heap values point at no object, so a message names the tag and the
    // words and never formats the value, which would read through the pointer.
    for value in values {
        let name = value.tag_name();
        let (tag, payload) = value.to_bits();
        assert_eq!((tag, payload), (value.tag, value.payload), "{name}");
        let back = Value::from_bits(tag, payload);
        assert!(
            back.bit_identical(value),
            "{name} came back as {} {:#x}",
            back.tag_name(),
            back.payload
        );
    }
}
