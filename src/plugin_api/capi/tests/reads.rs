// audited: 2026-12-12
//! The stable ABI's predicates agree with the accessors they guard: each value a predicate accepts, its accessors read.
//!
//! docs/plugins.md

use super::*;

// Spec: a value a predicate accepts, every accessor that predicate guards
// reads. `is_array` accepts an `@array`, so `array_len` and `array_get` read
// one as they read an array.
//
// The counter-factual: accessors that test for the immutable tag alone answer
// -1 and nil for an `@array`. A plugin that checked `is_array` and read -1
// took a script's `@[...]` of paths for an empty array, and found nothing.
#[test]
fn every_array_is_array_accepts_reads_through_the_accessors() {
    let mut heap = FiberHeap::new();
    let region = heap.new_runtime_region();
    let elements = [Value::int(7), Value::int(8)];
    let frozen = crate::value::build::array(&mut heap, elements, region);
    let thawed = crate::value::build::array_mut(&mut heap, elements, region);

    for (name, v) in [("array", frozen), ("@array", thawed)] {
        let raw = from_value(v);
        assert!(is_array(raw), "is_array accepts an {name}");
        assert_eq!(array_len(raw), 2, "array_len reads an {name}");
        for (idx, want) in elements.iter().enumerate() {
            let got = unsafe { to_value(array_get(raw, idx)) };
            assert_eq!(got, *want, "array_get reads element {idx} of an {name}");
        }
        let past = unsafe { to_value(array_get(raw, 2)) };
        assert!(past.is_nil(), "array_get past the end of an {name} is nil");
    }
}

// Spec: `is_struct` accepts an `@struct`, so `struct_len`, `struct_get`,
// `struct_key` and `struct_value` read one as they read a struct. The
// counter-factual is the array test's: -1, nil and null for an `@struct`.
#[test]
fn every_struct_is_struct_accepts_reads_through_the_accessors() {
    let mut heap = FiberHeap::new();
    let mut memo = crate::symbol::SymbolTable::new();
    let region = heap.new_runtime_region();
    let a = TableKey::Keyword(memo.keyword("a"));
    let b = TableKey::Keyword(memo.keyword("b"));
    let entries = std::collections::BTreeMap::from([(a, Value::int(1)), (b, Value::int(2))]);
    let frozen = crate::value::build::struct_from(&mut heap, entries.clone(), region);
    let thawed = crate::value::build::struct_mut_from(&mut heap, entries, region);

    for (name, v) in [("struct", frozen), ("@struct", thawed)] {
        let raw = from_value(v);
        assert!(is_struct(raw), "is_struct accepts an {name}");
        assert_eq!(struct_len(raw), 2, "struct_len reads an {name}");
        let got = unsafe { to_value(struct_get(raw, "b".as_ptr(), 1)) };
        assert_eq!(got, Value::int(2), "struct_get reads :b of an {name}");

        let mut ctx = ctx_with_memo(&mut heap, region, &mut memo);
        let mut read = Vec::new();
        for idx in 0..2 {
            let mut len = 0usize;
            let ptr = struct_key(&mut ctx, raw, idx, &mut len);
            assert!(!ptr.is_null(), "struct_key reads key {idx} of an {name}");
            let key = unsafe { std::str::from_utf8(std::slice::from_raw_parts(ptr, len)) };
            let value = unsafe { to_value(struct_value(raw, idx)) };
            read.push((key.expect("a key spells in UTF-8").to_string(), value));
        }
        read.sort_by(|x, y| x.0.cmp(&y.0));
        let want = vec![
            ("a".to_string(), Value::int(1)),
            ("b".to_string(), Value::int(2)),
        ];
        assert_eq!(
            read, want,
            "struct_key and struct_value pair up in an {name}"
        );
        let past = unsafe { to_value(struct_value(raw, 2)) };
        assert!(
            past.is_nil(),
            "struct_value past the end of an {name} is nil"
        );
    }
}

// The bytes a pointer-and-length accessor answers for `raw`, or `None` for a
// null pointer.
fn read_bytes(
    accessor: extern "C" fn([u64; 2], *mut usize) -> *const u8,
    raw: [u64; 2],
) -> Option<Vec<u8>> {
    let mut len = 0usize;
    let ptr = accessor(raw, &mut len);
    (!ptr.is_null()).then(|| unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec())
}

// Spec: `is_string` accepts an `@string` and `is_bytes` accepts `@bytes`, so
// `as_string` and `as_bytes` read one as they read its immutable twin. The
// counter-factual is the array test's: a null pointer, which a plugin's
// `get_string` turns into `None` for a value it was told is a string.
#[test]
fn every_string_and_bytes_the_predicates_accept_reads_through_the_accessors() {
    let mut heap = FiberHeap::new();
    let region = heap.new_runtime_region();
    let text = "plugin-read";
    let strings = [
        (
            "string",
            crate::value::build::string(&mut heap, text, region),
        ),
        (
            "@string",
            crate::value::build::string_mut(&mut heap, text.to_string(), region),
        ),
    ];
    let bytes = [
        (
            "bytes",
            crate::value::build::bytes(&mut heap, text.as_bytes().to_vec(), region),
        ),
        (
            "@bytes",
            crate::value::build::bytes_mut(&mut heap, text.as_bytes().to_vec(), region),
        ),
    ];

    for (name, v) in strings {
        let raw = from_value(v);
        assert!(is_string(raw), "is_string accepts an {name}");
        assert_eq!(
            read_bytes(as_string, raw).as_deref(),
            Some(text.as_bytes()),
            "as_string reads an {name}"
        );
    }
    for (name, v) in bytes {
        let raw = from_value(v);
        assert!(is_bytes(raw), "is_bytes accepts {name}");
        assert_eq!(
            read_bytes(as_bytes, raw).as_deref(),
            Some(text.as_bytes()),
            "as_bytes reads {name}"
        );
    }
}

// Spec: the pointer `as_string` answers outlives the call, a short string's
// included (docs/impl/inline.md).
//
// The counter-factual: a pointer into the callee's own copy of an inline
// string. Each call keeps that copy in the same frame slot, so the second
// call's bytes land where the first pointer reads, and it reads "cd".
#[test]
fn a_short_strings_bytes_outlive_the_call_that_answers_them() {
    let mut heap = FiberHeap::new();
    let region = heap.new_runtime_region();
    let first = from_value(crate::value::build::string(&mut heap, "ab", region));
    let second = from_value(crate::value::build::string(&mut heap, "cd", region));
    let (mut first_len, mut second_len) = (0usize, 0usize);
    let first_ptr = as_string(first, &mut first_len);
    let second_ptr = as_string(second, &mut second_len);
    let read =
        |ptr: *const u8, len: usize| unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec();
    assert_eq!(
        read(first_ptr, first_len),
        b"ab",
        "the first pointer still reads its string"
    );
    assert_eq!(read(second_ptr, second_len), b"cd");
}
