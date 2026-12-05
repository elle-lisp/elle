// audited: 2026-12-05
//! The array primitives: construct, fill, pop several, insert and remove, over @arrays and @strings.
//!
//! docs/arrays.md

use crate::primitives::def::RegionEffect;
use crate::primitives::def::RetType;
use crate::primitives::seq::{seq_pop, seq_push};
use crate::primitives::spec::{Kind, Mode, Place, Spec};
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_ERROR, SIG_OK};
use crate::value::types::Arity;
use crate::value::Value;

/// Create an array from arguments
pub(crate) fn prim_array(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    (SIG_OK, ctx.array_mut(args))
}

/// Create an immutable array from arguments
pub(crate) fn prim_tuple(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    (SIG_OK, ctx.array(args))
}

/// Create a mutable array of n elements, all set to fill.
///
/// Complements `@array` (which takes explicit elements) by supporting
/// pre-allocation of a fixed-size array with a uniform initial value.
/// Returns @array (mutable), not array (immutable).
pub(crate) fn prim_array_new(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let n = match args[0].as_int() {
        Some(i) => {
            if i < 0 {
                return (
                    SIG_ERROR,
                    ctx.error(
                        "argument-error",
                        "array/new: size must be non-negative".to_string(),
                    ),
                );
            }
            i as usize
        }
        None => return type_error!(ctx, args[0], "array/new", "integer"),
    };

    let fill = args[1];
    let vec = vec![fill; n];
    (SIG_OK, ctx.array_mut(vec))
}

/// Push a value onto the end of an array, string or bytes: a mutable one in
/// place, answering it, and an immutable one into a fresh copy.
#[allow(dead_code)] // used by wasm linker
pub(crate) fn prim_push(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    match seq_push(&args[0], args[1], ctx) {
        Ok(v) => (SIG_OK, v),
        Err(e) => (SIG_ERROR, e),
    }
}

/// Pop a value from the end of an @array or @string (mutates in place, returns the removed element)
pub(crate) fn prim_pop(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    match seq_pop(&args[0], ctx.unicode_generation(), ctx) {
        Ok(v) => (SIG_OK, v),
        Err(e) => (SIG_ERROR, e),
    }
}

/// Pop n values from the end of an @array or @string and return them as a new collection
pub(crate) fn prim_popn(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let n = match args[1].as_int() {
        Some(i) => {
            if i < 0 {
                return (
                    SIG_ERROR,
                    ctx.error(
                        "argument-error",
                        "popn: count must be non-negative".to_string(),
                    ),
                );
            }
            i as usize
        }
        None => return type_error!(ctx, args[1], "popn", "integer"),
    };

    if args[0].is_array_mut() {
        let removed = crate::value::arena::drain_tail_with_decref(ctx.heap_mut(), args[0], n);
        return (SIG_OK, ctx.array_mut(removed));
    }

    if let Some(len) = args[0].string_mut_read().map(|b| b.len()) {
        let span = len - n.min(len)..len;
        let removed = crate::value::arena::bytes_splice(ctx.heap_mut(), args[0], span, &[]);
        return (SIG_OK, ctx.string_mut(removed));
    }

    type_error!(ctx, args[0], "popn", "@array or @string")
}

/// Insert a value at an index in an @array or @string (mutates in place, returns the collection)
pub(crate) fn prim_insert(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    use crate::primitives::access::resolve_index;

    let raw_index = prim_arg!(ctx, args, 1, as_int, "insert", "integer");

    if args[0].is_array_mut() {
        let len = args[0].array_mut_read().map_or(0, |a| a.len());
        let index = match resolve_index(raw_index, len) {
            Some(i) => i,
            None => {
                if raw_index >= 0 && raw_index as usize <= len {
                    raw_index as usize
                } else if raw_index < 0 {
                    return (
                        SIG_ERROR,
                        ctx.error(
                            "argument-error",
                            format!("insert: index {} out of bounds (length {})", raw_index, len),
                        ),
                    );
                } else {
                    len
                }
            }
        };
        crate::value::arena::insert_with_incref(ctx.heap_mut(), args[0], index, args[2]);
        return (SIG_OK, args[0]);
    }

    if let Some(len) = args[0].string_mut_read().map(|b| b.len()) {
        let byte = match args[2].as_int() {
            Some(n) if (0..=255).contains(&n) => n as u8,
            Some(n) => {
                return (
                    SIG_ERROR,
                    ctx.error(
                        "argument-error",
                        format!("insert: byte value out of range 0-255: {}", n),
                    ),
                )
            }
            None => {
                return (
                    SIG_ERROR,
                    ctx.error(
                        "type-error",
                        format!(
                            "insert: @string value must be integer, got {}",
                            args[2].type_name()
                        ),
                    ),
                )
            }
        };
        let index = match resolve_index(raw_index, len) {
            Some(i) => i,
            None => {
                if raw_index >= 0 && raw_index as usize <= len {
                    raw_index as usize
                } else if raw_index < 0 {
                    return (
                        SIG_ERROR,
                        ctx.error(
                            "argument-error",
                            format!("insert: index {} out of bounds (length {})", raw_index, len),
                        ),
                    );
                } else {
                    len
                }
            }
        };
        crate::value::arena::bytes_splice(ctx.heap_mut(), args[0], index..index, &[byte]);
        return (SIG_OK, args[0]);
    }

    type_error!(ctx, args[0], "insert", "@array or @string")
}

/// Remove element(s) at an index from an @array or @string (mutates in place, returns the collection)
pub(crate) fn prim_remove(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    use crate::primitives::access::resolve_index;

    let raw_index = prim_arg!(ctx, args, 1, as_int, "remove", "integer");

    let count = if args.len() == 3 {
        match args[2].as_int() {
            Some(i) => {
                if i < 0 {
                    return (
                        SIG_ERROR,
                        ctx.error(
                            "argument-error",
                            "remove: count must be non-negative".to_string(),
                        ),
                    );
                }
                i as usize
            }
            None => return type_error!(ctx, args[2], "remove", "integer"),
        }
    } else {
        1
    };

    if args[0].is_array_mut() {
        let len = args[0].array_mut_read().map_or(0, |a| a.len());
        if let Some(index) = resolve_index(raw_index, len) {
            let remove_count = std::cmp::min(count, len - index);
            for _ in 0..remove_count {
                crate::value::arena::remove_at_with_decref(ctx.heap_mut(), args[0], index);
            }
        }
        return (SIG_OK, args[0]);
    }

    if let Some(len) = args[0].string_mut_read().map(|b| b.len()) {
        if let Some(index) = resolve_index(raw_index, len) {
            let span = index..index + count.min(len - index);
            crate::value::arena::bytes_splice(ctx.heap_mut(), args[0], span, &[]);
        }
        return (SIG_OK, args[0]);
    }

    type_error!(ctx, args[0], "remove", "@array or @string")
}

primitive! {
    "array" => prim_tuple {
        ret: RetType::Array,
        arity: Arity::AtLeast(0),
        doc: "Create an immutable array from arguments.",
        category: "array",
        example: "(array 1 2 3) #=> [1 2 3]",
        effect: RegionEffect::Fresh,
        spec: Some(Spec::rest(&[], Mode::Returned, Kind::Fresh)),
    }
    "@array" => prim_array {
        ret: RetType::MutableArray,
        arity: Arity::AtLeast(0),
        doc: "Create a mutable array from arguments.",
        category: "array",
        example: "(@array 1 2 3) #=> @[1 2 3]",
        effect: RegionEffect::Fresh,
        spec: Some(Spec::rest(&[], Mode::Stored(Place::Result), Kind::Fresh).mutable()),
    }
    "array/new" => prim_array_new {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Create a mutable array of n elements, all set to fill value.",
        params: &["n", "fill"],
        category: "array",
        example: "(array/new 3 0) #=> @[0 0 0]",
        effect: RegionEffect::Fresh,
    }
    // `pop` is a stdlib `(match (type-of coll) …)` wrapper (src/stdlib.lisp) over the
    // monomorphic funnel intrinsics `%pop`/`%pop-string`/`%pop-bytes`, so the region
    // solver reaches each on a proven container (the pop-family peer of the
    // `push`/`add`/`del` wrappers). No polymorphic `pop` native remains.
    "popn" => prim_popn {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Remove the last n elements of an @array, or the last n graphemes of an @string, and return them as a new @array or @string. Mutates the original.",
        params: &["arr", "n"],
        category: "array",
        example: "(popn @[1 2 3 4] 2) #=> @[3 4]",
        effect: RegionEffect::Fresh,
    }
    "insert" => prim_insert {
        signal: Signal::errors(),
        arity: Arity::Exact(3),
        doc: "Insert a value at an index of an @array, or one grapheme at a grapheme index of an @string, which stays one grapheme as put keeps it. Mutates in place, returns the collection.",
        params: &["arr", "idx", "val"],
        category: "array",
        example: "(insert @[1 3] 1 2) #=> @[1 2 3]",
        effect: RegionEffect::PassThrough,
        spec: Some(Spec::fixed(
            &[Mode::Returned, Mode::Borrowed, Mode::Stored(Place::Param(0))],
            Kind::Itself(0),
        )),
    }
    "remove" => prim_remove {
        signal: Signal::errors(),
        arity: Arity::Range(2, 3),
        doc: "Remove count elements (one by default) at an index of an @array, or count graphemes of an @string. Mutates in place, returns the collection.",
        params: &["arr", "idx", "count"],
        category: "array",
        example: "(remove @[1 2 3] 1) #=> @[1 3]",
        effect: RegionEffect::PassThrough,
    }
}

#[cfg(test)]
mod tests;
