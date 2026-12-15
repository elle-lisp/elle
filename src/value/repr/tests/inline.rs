// audited: 2026-12-12
//! A string of 8 bytes or fewer is built inline, and its two forms are one value to equality, order, hash and key.
//!
//! docs/impl/inline.md

use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

use crate::value::arena::region_of;
use crate::value::build;
use crate::value::fiberheap::FiberHeap;
use crate::value::types::TableKey;
use crate::value::Value;

/// The hash `Value` gives `v`.
fn hash_of(v: &Value) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// Each string constructor makes a string of 8 bytes or fewer in the value
/// itself: no heap object and no region. Nine bytes go to the heap.
///
/// The counter-factual: a heap object per short string, which takes a region
/// and a page of its own for every grapheme a string walk reads.
#[test]
fn a_string_of_eight_bytes_or_fewer_is_built_inline() {
    let mut heap = FiberHeap::new();
    let region = heap.new_runtime_region();
    for text in ["", "a", "ab", "é", "日本", "🙂", "abcdefgh"] {
        let v = build::string(&mut heap, text, region);
        assert!(!v.is_heap(), "{text:?} lives in its value");
        assert!(v.is_string(), "{text:?} is a string");
        assert_eq!(v.as_str(), Some(text), "{text:?} reads back");
        assert_eq!(v.with_text(str::to_string).as_deref(), Some(text));
        assert_eq!(region_of(&heap, v), None, "{text:?} belongs to no region");
        assert_eq!(v.type_name(), "string");
    }
    let long = build::string(&mut heap, "abcdefghi", region);
    assert!(long.is_heap(), "nine bytes live on the heap");
    assert_eq!(long.as_str(), Some("abcdefghi"));
}

/// Two inline strings with the same bytes are the same 16 bytes, wherever
/// each was built, because every byte past the length is zero.
///
/// The counter-factual: bytes past the length left as they fell, so two equal
/// strings differ in their payloads and a bit compare calls them apart.
#[test]
fn equal_inline_strings_are_the_same_sixteen_bytes() {
    let mut heap = FiberHeap::new();
    let (one, two) = (heap.new_runtime_region(), heap.new_runtime_region());
    let a = build::string(&mut heap, "ab", one);
    let b = build::string(&mut heap, String::from("ab"), two);
    assert!(a.bit_identical(b), "two builds of \"ab\" are one value");
    let c = build::string(&mut heap, "abc", one);
    assert!(!a.bit_identical(c), "\"ab\" and \"abc\" differ");
}

/// A string view of 8 bytes or fewer is an inline copy, and a longer view
/// stays a heap header over its source.
///
/// The counter-factual: a short view as a heap header over its source, which
/// costs a region per grapheme `rest` and `slice` read.
#[test]
fn a_short_string_view_is_inline() {
    let mut heap = FiberHeap::new();
    let (home, call) = (heap.new_runtime_region(), heap.new_runtime_region());
    let source = build::string(&mut heap, "abcdefghijkl", home);
    let text = source.as_str().expect("a string");
    let short = build::string_view(&mut heap, &text[2..5], call);
    assert!(!short.is_heap(), "a three-byte view lives in its value");
    assert_eq!(short.as_str(), Some("cde"));
    let long = build::string_view(&mut heap, &text[1..11], call);
    assert!(long.is_heap(), "a ten-byte view is a heap header");
    assert_eq!(long.as_str(), Some("bcdefghijk"));
}

/// A bytes view of 8 bytes or fewer copies its backing into the call's
/// region, so a view of an inline string's bytes holds no pointer into the
/// value it was read from.
///
/// The counter-factual: a header over the backing, which for an inline
/// string is the address of a copy of the value on some stack.
#[test]
fn a_short_bytes_view_copies_its_backing() {
    let mut heap = FiberHeap::new();
    let (home, call) = (heap.new_runtime_region(), heap.new_runtime_region());
    let source = build::string(&mut heap, "abc", home);
    let text = source.as_str().expect("a string");
    let view = build::bytes_view(&mut heap, text.as_bytes(), call);
    let bytes = view.as_bytes().expect("bytes");
    assert_eq!(bytes, b"abc");
    assert_eq!(
        heap.region_of_ptr(bytes.as_ptr() as *const ()),
        call.get(),
        "the view's bytes lie in the call's region"
    );
}

/// The heap form and the inline form of one string are one value to
/// `PartialEq`, `=`, the order, the hash and a struct key, and the order of
/// two strings of either form is the order of their bytes.
///
/// The counter-factual: the immediate path, which compares two values by
/// their bits and calls a heap value unequal to every immediate.
#[test]
fn a_heap_string_and_an_inline_string_of_the_same_bytes_are_one_value() {
    let mut vm = crate::vm::VM::new();
    let vm_ptr: *mut crate::vm::VM = &mut vm as *mut _;
    let heap = unsafe { &mut *vm.heap_ptr };
    let region = heap.new_runtime_region();
    let inline = build::string(heap, "ab", region);
    let long = build::string(heap, "aaaaaaaaaa", region);
    let traited = {
        let mut ctx = crate::primitives::ctx::NativeCtx::with_region_vm(region, heap, vm_ptr);
        let table = ctx.struct_from(std::collections::BTreeMap::new());
        let (bits, v) = crate::primitives::traits::prim_with_traits(&mut ctx, &[inline, table]);
        assert_eq!(
            bits,
            crate::value::fiber::SIG_OK,
            "with-traits takes a short string"
        );
        v
    };
    assert!(traited.is_heap(), "a traited string lives on the heap");
    let heap = unsafe { &mut *vm.heap_ptr };
    let thawed = build::string_mut(heap, "ab".to_string(), region);

    for (name, other) in [("the traited copy", traited), ("an @string", thawed)] {
        assert!(inline == other, "{name} is identical to the inline string");
        assert!(
            crate::value::repr::eq::eq_with(
                &inline,
                &other,
                crate::value::repr::eq::Relation::Numeric
            ),
            "{name} is = to the inline string"
        );
        assert_eq!(inline.cmp(&other), Ordering::Equal, "{name} orders with it");
        assert_eq!(other.cmp(&inline), Ordering::Equal, "and it with {name}");
        assert_eq!(hash_of(&inline), hash_of(&other), "{name} hashes alike");
    }
    assert_eq!(
        inline.cmp(&long),
        Ordering::Greater,
        "\"ab\" orders after \"aaaaaaaaaa\""
    );
    assert_eq!(long.cmp(&inline), Ordering::Less);

    let probe = TableKey::from_value(&inline).expect("a string is a key");
    let held = TableKey::from_value(&traited).expect("a traited string is a key");
    assert!(probe == held, "a key of either form equals the other");
    assert_eq!(probe.cmp(&held), Ordering::Equal);
}

/// Interning an inline string key copies nothing: the stored key is the
/// probe's own value, and holds no region.
///
/// The counter-factual: a copy into the struct's region, which allocates a
/// heap string for a key that needs none.
#[test]
fn an_inline_key_interns_as_itself() {
    let mut heap = FiberHeap::new();
    let (home, store) = (heap.new_runtime_region(), heap.new_runtime_region());
    let text = build::string(&mut heap, "key", home);
    let probe = TableKey::from_value(&text).expect("a string is a key");
    let stored = probe.intern_into(&mut heap, store);
    assert!(
        stored.to_value().bit_identical(text),
        "the stored key is the probe's value"
    );
    assert_eq!(region_of(&heap, stored.to_value()), None);
}
