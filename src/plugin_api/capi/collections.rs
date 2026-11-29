// audited: 2026-11-29
//! Stable-ABI reads of arrays and structs, mutable ones included, and the list-to-array conversion.
//!
//! docs/plugins.md
//!
//! A read copies a `Value` or a length out of the heap object, so it takes no
//! `CallCtx`. `list_to_array` allocates a fresh array, so it threads the call's
//! `CallCtx` in.

use super::super::*;
use super::{from_value, intern_str, to_value, with_ctx, CallCtx};

// ── Struct access ─────────────────────────────────────────────────────

/// The entry at `idx` of a struct or an `@struct`, in key order. An
/// `@struct` has no indexed read, so an index walks its entries.
fn struct_entry(v: Value, idx: usize) -> Option<(TableKey, Value)> {
    match v.struct_mut_read() {
        Some(read) => read.iter().nth(idx).map(|(k, v)| (*k, *v)),
        None => v.as_struct().and_then(|entries| entries.get(idx).copied()),
    }
}

pub(in crate::plugin_api) extern "C" fn struct_get(
    val: [u64; 2],
    key_ptr: *const u8,
    key_len: usize,
) -> [u64; 2] {
    let v = unsafe { to_value(val) };
    let key_str =
        unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(key_ptr, key_len)) };
    let key = TableKey::keyword(key_str);
    let found = match v.struct_mut_read() {
        Some(read) => read.get(&key),
        None => v
            .as_struct()
            .and_then(|entries| crate::value::sorted_struct_get(entries, &key).copied()),
    };
    from_value(found.unwrap_or(Value::NIL))
}

pub(in crate::plugin_api) extern "C" fn struct_len(val: [u64; 2]) -> isize {
    let v = unsafe { to_value(val) };
    let len = match v.struct_mut_read() {
        Some(read) => read.len() as isize,
        None => v.as_struct().map_or(-1, |entries| entries.len() as isize),
    };
    len
}

pub(in crate::plugin_api) extern "C" fn struct_key(
    ctx: *mut super::CallCtx,
    val: [u64; 2],
    idx: usize,
    out_len: *mut usize,
) -> *const u8 {
    let v = unsafe { to_value(val) };
    let Some((key, _)) = struct_entry(v, idx) else {
        return std::ptr::null();
    };
    let s = match key {
        TableKey::Keyword(hash) => {
            let symbols = unsafe { ctx.as_ref().and_then(|c| c.symbols.as_ref()) };
            match crate::value::keyword::resolve_keyword_name(symbols, hash) {
                Some(name) => intern_str(name.to_string()),
                None => return std::ptr::null(),
            }
        }
        TableKey::String(v) => {
            intern_str(v.as_str().expect("a string key holds a string").to_string())
        }
        _ => return std::ptr::null(),
    };
    unsafe { *out_len = s.len() };
    s.as_ptr()
}

pub(in crate::plugin_api) extern "C" fn struct_value(val: [u64; 2], idx: usize) -> [u64; 2] {
    let v = unsafe { to_value(val) };
    from_value(struct_entry(v, idx).map_or(Value::NIL, |(_, value)| value))
}

// ── Array access ──────────────────────────────────────────────────────

pub(in crate::plugin_api) extern "C" fn array_len(val: [u64; 2]) -> isize {
    let v = unsafe { to_value(val) };
    let len = match v.array_mut_read() {
        Some(read) => read.len() as isize,
        None => v.as_array().map_or(-1, |elements| elements.len() as isize),
    };
    len
}

pub(in crate::plugin_api) extern "C" fn array_get(val: [u64; 2], idx: usize) -> [u64; 2] {
    let v = unsafe { to_value(val) };
    let element = match v.array_mut_read() {
        Some(read) => read.get(idx).copied(),
        None => v.as_array().and_then(|elements| elements.get(idx).copied()),
    };
    from_value(element.unwrap_or(Value::NIL))
}

// ── List → array conversion ───────────────────────────────────────────

/// Convert a proper list (pair chain) to an immutable array.
/// Returns nil if the value is not a proper list.
pub(in crate::plugin_api) extern "C" fn list_to_array(
    ctx: *mut CallCtx,
    val: [u64; 2],
) -> [u64; 2] {
    let v = unsafe { to_value(val) };
    from_value(unsafe {
        with_ctx(ctx, |heap, region| match v.list_to_vec_in(heap) {
            Ok(items) => crate::value::build::array(heap, items, region),
            Err(_) => Value::NIL,
        })
    })
}
