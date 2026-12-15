// audited: 2026-12-12
//! Stable-ABI value accessors, type predicates, keyword spelling and equality.
//!
//! docs/plugins.md
//!
//! None of them allocates. Only `as_keyword_name` takes a `CallCtx`, to spell
//! a keyword through the calling instance's memo.

use super::{intern_str, to_value};

/// Answer `span`'s pointer and write its length to `out_len`, or answer null.
fn hand_out(span: Option<(*const u8, usize)>, out_len: *mut usize) -> *const u8 {
    match span {
        Some((ptr, len)) => {
            unsafe { *out_len = len };
            ptr
        }
        None => std::ptr::null(),
    }
}

// ── Accessors ─────────────────────────────────────────────────────────

pub(in crate::plugin_api) extern "C" fn as_int(val: [u64; 2], out: *mut i64) -> bool {
    let v = unsafe { to_value(val) };
    if let Some(n) = v.as_int() {
        unsafe { *out = n };
        true
    } else {
        false
    }
}

pub(in crate::plugin_api) extern "C" fn as_float(val: [u64; 2], out: *mut f64) -> bool {
    let v = unsafe { to_value(val) };
    if let Some(f) = v.as_float() {
        unsafe { *out = f };
        true
    } else {
        false
    }
}

pub(in crate::plugin_api) extern "C" fn as_bool(val: [u64; 2]) -> i32 {
    let v = unsafe { to_value(val) };
    if !v.is_bool() {
        -1
    } else if v.is_truthy() {
        1
    } else {
        0
    }
}

pub(in crate::plugin_api) extern "C" fn is_nil(val: [u64; 2]) -> bool {
    let v = unsafe { to_value(val) };
    v.is_nil()
}

pub(in crate::plugin_api) extern "C" fn is_truthy(val: [u64; 2]) -> bool {
    let v = unsafe { to_value(val) };
    v.is_truthy()
}

/// The bytes of a string or an `@string`. An `@string`'s pointer outlives its
/// read guard. It stays valid because a plugin call is synchronous and the
/// ABI has no entry point that writes a store. An inline string's bytes lie in
/// this call's copy of the value, so it answers an interned copy, which lives
/// as long as the process (docs/impl/inline.md).
pub(in crate::plugin_api) extern "C" fn as_string(val: [u64; 2], out_len: *mut usize) -> *const u8 {
    let v = unsafe { to_value(val) };
    let span = match v.string_mut_read() {
        Some(read) => Some((read.as_ptr(), read.len())),
        None if v.is_heap() => v.with_string(|s| (s.as_ptr(), s.len())),
        None => v
            .as_str()
            .map(|s| intern_str(s.to_string()))
            .map(|s| (s.as_ptr(), s.len())),
    };
    hand_out(span, out_len)
}

/// The bytes of a bytes or a `@bytes`, whose pointer outlives its read guard
/// as an `@string`'s does in `as_string`.
pub(in crate::plugin_api) extern "C" fn as_bytes(val: [u64; 2], out_len: *mut usize) -> *const u8 {
    let v = unsafe { to_value(val) };
    let span = match v.bytes_mut_read() {
        Some(read) => Some((read.as_ptr(), read.len())),
        None => v.as_bytes().map(|b| (b.as_ptr(), b.len())),
    };
    hand_out(span, out_len)
}

pub(in crate::plugin_api) extern "C" fn type_name_of(
    val: [u64; 2],
    out_len: *mut usize,
) -> *const u8 {
    let v = unsafe { to_value(val) };
    let name = v.type_name();
    unsafe { *out_len = name.len() };
    name.as_ptr()
}

// ── Type predicates ───────────────────────────────────────────────────

pub(in crate::plugin_api) extern "C" fn is_string(val: [u64; 2]) -> bool {
    let v = unsafe { to_value(val) };
    v.is_string() || v.is_string_mut()
}

pub(in crate::plugin_api) extern "C" fn is_keyword(val: [u64; 2]) -> bool {
    unsafe { to_value(val) }.is_keyword()
}

pub(in crate::plugin_api) extern "C" fn is_bytes(val: [u64; 2]) -> bool {
    let v = unsafe { to_value(val) };
    v.is_bytes() || v.is_bytes_mut()
}

pub(in crate::plugin_api) extern "C" fn is_array(val: [u64; 2]) -> bool {
    let v = unsafe { to_value(val) };
    v.is_array() || v.is_array_mut()
}

pub(in crate::plugin_api) extern "C" fn is_struct(val: [u64; 2]) -> bool {
    let v = unsafe { to_value(val) };
    v.is_struct() || v.is_struct_mut()
}

pub(in crate::plugin_api) extern "C" fn is_int(val: [u64; 2]) -> bool {
    unsafe { to_value(val) }.is_int()
}

pub(in crate::plugin_api) extern "C" fn is_float(val: [u64; 2]) -> bool {
    unsafe { to_value(val) }.is_float()
}

pub(in crate::plugin_api) extern "C" fn is_bool_val(val: [u64; 2]) -> bool {
    unsafe { to_value(val) }.is_bool()
}

pub(in crate::plugin_api) extern "C" fn is_external(val: [u64; 2]) -> bool {
    unsafe { to_value(val) }.is_external()
}

// ── Keyword access ────────────────────────────────────────────────────

pub(in crate::plugin_api) extern "C" fn as_keyword_name(
    ctx: *mut super::CallCtx,
    val: [u64; 2],
    out_len: *mut usize,
) -> *const u8 {
    let v = unsafe { to_value(val) };
    let symbols = unsafe { ctx.as_ref().and_then(|c| c.symbols.as_ref()) };
    if let Some(name) = v
        .keyword_hash()
        .and_then(|h| crate::value::keyword::resolve_keyword_name(symbols, h))
    {
        let interned = intern_str(name.to_string());
        unsafe { *out_len = interned.len() };
        interned.as_ptr()
    } else {
        std::ptr::null()
    }
}

// ── Equality ──────────────────────────────────────────────────────────

pub(in crate::plugin_api) extern "C" fn value_eq(a: [u64; 2], b: [u64; 2]) -> bool {
    let va = unsafe { to_value(a) };
    let vb = unsafe { to_value(b) };
    va == vb
}
