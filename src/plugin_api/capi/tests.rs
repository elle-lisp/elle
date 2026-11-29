// audited: 2026-11-29
//! The stable ABI's constructors allocate where their ctx says, and its predicates agree with the accessors they guard.
//!
//! docs/impl/region/ctx.md
//! docs/plugins.md

use super::*;
use crate::value::arena::region_of;
use crate::value::fiberheap::FiberHeap;

// Spec: a stable-ABI constructor allocates into the region carried by the
// `CallCtx` it is handed, never an ambient or thread-scoped default. The
// region is an explicit argument, so it cannot be stale, missing, or belong
// to a different call.
//
// The counter-factual: a `with_ctx` that mints a fresh region
// (`heap.new_runtime_region()`) instead of `cx.region`, or reads a hardcoded
// one, makes `region_of` report the wrong region, and every assert here fails.

fn ctx_over(heap: &mut FiberHeap, region: crate::hir::region::RuntimeRegion) -> CallCtx {
    CallCtx {
        region,
        heap: heap as *mut FiberHeap,
        symbols: std::ptr::null_mut(),
    }
}

#[test]
fn make_string_born_in_ctx_region() {
    let mut heap = FiberHeap::new();
    let region = heap.new_runtime_region();
    let s = "plugin-built";
    let v = {
        let mut ctx = ctx_over(&mut heap, region);
        unsafe { to_value(make_string(&mut ctx, s.as_ptr(), s.len())) }
    };
    assert!(v.is_string(), "make_string must return a string");
    assert_eq!(
        region_of(&heap, v),
        Some(region),
        "make_string must allocate into the region carried by its ctx",
    );
}

#[test]
fn make_array_and_struct_born_in_ctx_region() {
    let mut heap = FiberHeap::new();
    let region = heap.new_runtime_region();

    let elem = from_value(Value::int(7));
    let arr = {
        let mut ctx = ctx_over(&mut heap, region);
        unsafe { to_value(make_array(&mut ctx, [elem].as_ptr(), 1)) }
    };
    assert!(arr.is_array(), "make_array must return an array");
    assert_eq!(
        region_of(&heap, arr),
        Some(region),
        "make_array must allocate into the region carried by its ctx",
    );

    let key = "k";
    let kv = ElleKVRaw {
        key: key.as_ptr(),
        key_len: key.len(),
        value: from_value(Value::int(1)),
    };
    let st = {
        let mut ctx = ctx_over(&mut heap, region);
        unsafe { to_value(make_struct(&mut ctx, [kv].as_ptr(), 1)) }
    };
    assert!(st.is_struct(), "make_struct must return a struct");
    assert_eq!(
        region_of(&heap, st),
        Some(region),
        "make_struct must allocate into the region carried by its ctx",
    );
}

// The capability is per call: two ctxs naming different regions on the same
// heap route their allocations to their own regions. A single ambient slot
// would answer whichever region was installed last; an explicit per-call
// argument cannot be reached or overridden by a sibling call.
#[test]
fn distinct_ctxs_route_to_distinct_regions() {
    let mut heap = FiberHeap::new();
    let r1 = heap.new_runtime_region();
    let r2 = heap.new_runtime_region();
    assert_ne!(r1, r2, "test needs two distinct regions");

    let a = "a";
    let v1 = {
        let mut c = ctx_over(&mut heap, r1);
        unsafe { to_value(make_string(&mut c, a.as_ptr(), a.len())) }
    };
    let v2 = {
        let mut c = ctx_over(&mut heap, r2);
        unsafe { to_value(make_string(&mut c, a.as_ptr(), a.len())) }
    };

    assert_eq!(region_of(&heap, v1), Some(r1));
    assert_eq!(
        region_of(&heap, v2),
        Some(r2),
        "the second ctx's region must be honored, not overridden by an ambient slot",
    );
}

// A ctx that carries a real memo, for the naming asserts below.
fn ctx_with_memo(
    heap: &mut FiberHeap,
    region: crate::hir::region::RuntimeRegion,
    memo: &mut crate::symbol::SymbolTable,
) -> CallCtx {
    CallCtx {
        region,
        heap: heap as *mut FiberHeap,
        symbols: memo as *mut crate::symbol::SymbolTable,
    }
}

// Spec: a name that arrives from a plugin is learned by the instance the call
// belongs to, because nothing else can spell it — the string lives in the
// plugin's `.so`, so the static vocabulary cannot carry it
// (docs/impl/symbol.md).
//
// The external's type name is the one step removed: it is not a keyword when
// the plugin hands it over, but `(type-of …)` mints one from it, so an
// unlearned name makes every `type-of` on that handle print
// `#<keyword:hash>` and refuses to encode as JSON.
#[test]
fn a_plugin_name_is_learned_by_the_calling_instance() {
    let mut heap = FiberHeap::new();
    let mut memo = crate::symbol::SymbolTable::new();
    let region = heap.new_runtime_region();

    let kw = "plugin-keyword-xt";
    let ext = "plugin-external-xt";
    {
        let mut ctx = ctx_with_memo(&mut heap, region, &mut memo);
        make_keyword(&mut ctx, kw.as_ptr(), kw.len());
        make_external(
            &mut ctx,
            ext.as_ptr(),
            ext.len(),
            std::ptr::null_mut(),
            None,
        );
    }

    assert_eq!(
        memo.keyword_name(crate::value::keyword::keyword_hash(kw)),
        Some(kw),
        "a plugin-minted keyword is learned by the instance the call belongs to",
    );
    assert_eq!(
        memo.keyword_name(crate::value::keyword::keyword_hash(ext)),
        Some(ext),
        "an external's type name is learned too — `type-of` mints a keyword from it",
    );
}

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
            crate::value::build::string_mut(&mut heap, text.as_bytes().to_vec(), region),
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
