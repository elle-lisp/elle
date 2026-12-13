// audited: 2026-12-12
//! The stable ABI's constructors allocate where their ctx says, and the calling instance learns each name a plugin hands over.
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

    let a = "a string past eight bytes";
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

// An error's kind becomes the keyword of its `:error` field, and the plugin
// names it, so `make_error` is a learning site as `make_keyword` is. An
// unlearned kind prints `#<keyword:hash>` wherever the error is shown.
#[test]
fn a_plugin_error_kind_is_learned_by_the_calling_instance() {
    let mut heap = FiberHeap::new();
    let mut memo = crate::symbol::SymbolTable::new();
    let region = heap.new_runtime_region();

    let kind = "plugin-error-kind-xt";
    let msg = "it failed";
    {
        let mut ctx = ctx_with_memo(&mut heap, region, &mut memo);
        make_error(&mut ctx, kind.as_ptr(), kind.len(), msg.as_ptr(), msg.len());
    }

    assert_eq!(
        memo.keyword_name(crate::value::keyword::keyword_hash(kind)),
        Some(kind),
        "a plugin error's kind is learned by the instance the call belongs to",
    );
}

mod reads;
