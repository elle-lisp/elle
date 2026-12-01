// audited: 2026-11-30
//! The bytes and @bytes primitives: construct binary data, render it as hex, and slice a sequence.
//!
//! docs/bytes.md

use crate::primitives::ctx::NativeCtx;
use crate::primitives::def::{RegionEffect, RetType};
use crate::primitives::seq::seq_slice;
use crate::primitives::spec::{Kind, Mode, Spec};
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_ERROR, SIG_OK};
use crate::value::types::Arity;
use crate::value::Value;

pub(crate) mod find;

/// Create immutable bytes from integer arguments, or from a single string/keyword.
///
/// With integer arguments: each must be 0-255, assembled into a byte sequence.
/// With a single string argument: encodes as UTF-8 bytes.
/// With a single keyword argument: converts keyword name to UTF-8 bytes.
pub(crate) fn prim_bytes(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    // Single-argument coercion. `bytes` ALWAYS yields new immutable bytes: the
    // constructor's mutability is its contract, overriding the argument's (a
    // result that inherited the argument's mutability would make `(bytes @x)`
    // mutable — inverting the name; pinned by tests/lang/bytes.lisp), and its
    // `:spec` declares a fresh result.
    if args.len() == 1 {
        // bytes → bytes (a copy, never the argument itself)
        if let Some(b) = args[0].as_bytes() {
            return (SIG_OK, ctx.bytes(b.to_vec()));
        }
        // @bytes → bytes (copy to immutable)
        if let Some(bytes) = args[0].bytes_mut_read() {
            return (SIG_OK, ctx.bytes(bytes.to_vec()));
        }
        // @string → bytes (immutable)
        if let Some(bytes) = args[0].string_mut_read() {
            return (SIG_OK, ctx.bytes(bytes.to_vec()));
        }
        // string → bytes (immutable)
        if let Some(data) = args[0].with_string(|s| s.as_bytes().to_vec()) {
            return (SIG_OK, ctx.bytes(data));
        }
        if let Some(name) = ctx.keyword_spelling(args[0]) {
            return (SIG_OK, ctx.bytes(name.as_bytes().to_vec()));
        }
    }
    // Integer arguments: each must be 0-255
    let mut data = Vec::with_capacity(args.len());
    for (i, arg) in args.iter().enumerate() {
        match arg.as_int() {
            Some(n) if (0..=255).contains(&n) => data.push(n as u8),
            Some(n) => {
                return (
                    SIG_ERROR,
                    ctx.error(
                        "argument-error",
                        format!("bytes: byte {} out of range 0-255: {}", i, n),
                    ),
                )
            }
            None => {
                return (
                    SIG_ERROR,
                    ctx.error(
                        "type-error",
                        format!(
                            "bytes: expected integer, got {} at position {}",
                            arg.type_name(),
                            i
                        ),
                    ),
                )
            }
        }
    }
    (SIG_OK, ctx.bytes(data))
}

/// Create mutable @bytes from integer arguments, or from a single string/keyword.
///
/// With integer arguments: each must be 0-255, assembled into a byte sequence.
/// With a single string argument: encodes as UTF-8 bytes.
/// With a single keyword argument: converts keyword name to UTF-8 bytes.
pub(crate) fn prim_bytes_mut(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    // Single-argument coercion. `@bytes` ALWAYS yields mutable: the
    // constructor's mutability overrides the argument's (a result that inherited
    // the argument's mutability would make `(@bytes x)` immutable — inverting the
    // name; pinned by tests/lang/bytes.lisp).
    if args.len() == 1 {
        // @bytes → @bytes (already mutable: share, no copy)
        if args[0].is_bytes_mut() {
            return (SIG_OK, args[0]);
        }
        // bytes → @bytes (copy to mutable)
        if let Some(b) = args[0].as_bytes() {
            return (SIG_OK, ctx.bytes_mut(b.to_vec()));
        }
        if let Some(bytes) = args[0].string_mut_read() {
            return (SIG_OK, ctx.bytes_mut(bytes.to_vec()));
        }
        if let Some(data) = args[0].with_string(|s| s.as_bytes().to_vec()) {
            return (SIG_OK, ctx.bytes_mut(data));
        }
        if let Some(name) = ctx.keyword_spelling(args[0]) {
            return (SIG_OK, ctx.bytes_mut(name.as_bytes().to_vec()));
        }
    }
    // Integer arguments: each must be 0-255
    let mut data = Vec::with_capacity(args.len());
    for (i, arg) in args.iter().enumerate() {
        match arg.as_int() {
            Some(n) if (0..=255).contains(&n) => data.push(n as u8),
            Some(n) => {
                return (
                    SIG_ERROR,
                    ctx.error(
                        "argument-error",
                        format!("@bytes: byte {} out of range 0-255: {}", i, n),
                    ),
                )
            }
            None => {
                return (
                    SIG_ERROR,
                    ctx.error(
                        "type-error",
                        format!(
                            "@bytes: expected integer, got {} at position {}",
                            arg.type_name(),
                            i
                        ),
                    ),
                )
            }
        }
    }
    (SIG_OK, ctx.bytes_mut(data))
}

/// Encode a byte slice as a lowercase hex string (2 chars per byte).
fn bytes_to_hex_string(b: &[u8]) -> String {
    b.iter().map(|byte| format!("{:02x}", byte)).collect()
}

/// Validate and collect byte values from an iterator of `Value`.
///
/// Returns `Ok(Vec<u8>)` on success, or `Err((SignalBits, Value))` on the
/// first invalid element, whose index the error names.
fn collect_byte_values<I>(iter: I, ctx: &mut NativeCtx) -> Result<Vec<u8>, (SignalBits, Value)>
where
    I: IntoIterator<Item = Value>,
{
    let mut out = Vec::new();
    for (i, v) in iter.into_iter().enumerate() {
        match v.as_int() {
            Some(n) if (0..=255).contains(&n) => out.push(n as u8),
            Some(n) => {
                return Err((
                    SIG_ERROR,
                    ctx.error(
                        "value-error",
                        format!("seq->hex: byte at index {} out of range 0-255: {}", i, n),
                    ),
                ));
            }
            None => {
                return Err((
                    SIG_ERROR,
                    ctx.error(
                        "type-error",
                        format!(
                            "seq->hex: element at index {} must be integer, got {}",
                            i,
                            v.type_name()
                        ),
                    ),
                ));
            }
        }
    }
    Ok(out)
}

/// seq->hex: convert bytes, @bytes, array, @array, list, or integer to a
/// lowercase hex string.
///
/// Mutability rule: mutable input (@bytes, @array) → @string.
/// Everything else (bytes, array, list, integer) → string.
///
/// Integer input: big-endian, minimal bytes, no leading zero bytes except
/// that 0 itself produces "00".  Negative integers → value-error.
pub(crate) fn prim_seq_to_hex(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    // Immutable bytes → immutable string
    if let Some(b) = args[0].as_bytes() {
        return (SIG_OK, ctx.string(bytes_to_hex_string(b)));
    }

    // Mutable @bytes → mutable @string
    if let Some(bytes) = args[0].bytes_mut_read() {
        let hex = bytes_to_hex_string(&bytes);
        return (SIG_OK, ctx.string_mut(hex.into_bytes()));
    }

    // Integer: big-endian minimal bytes, at least 1 byte
    if let Some(n) = args[0].as_int() {
        if n < 0 {
            return (
                SIG_ERROR,
                ctx.error(
                    "value-error",
                    format!("seq->hex: negative integers not supported, got {}", n),
                ),
            );
        }
        // Extract big-endian bytes and strip leading zeros, keeping at least 1 byte.
        let be = (n as u64).to_be_bytes();
        let start = be.iter().position(|&b| b != 0).unwrap_or(be.len() - 1);
        return (SIG_OK, ctx.string(bytes_to_hex_string(&be[start..])));
    }

    // Immutable array → immutable string
    if let Some(elems) = args[0].as_array() {
        return match collect_byte_values(elems.iter().copied(), ctx) {
            Ok(bytes) => (SIG_OK, ctx.string(bytes_to_hex_string(&bytes))),
            Err(e) => e,
        };
    }

    // Mutable @array → mutable @string
    if let Some(elems) = args[0].array_mut_read() {
        return match collect_byte_values(elems.iter().copied(), ctx) {
            Ok(bytes) => {
                let hex = bytes_to_hex_string(&bytes);
                (SIG_OK, ctx.string_mut(hex.into_bytes()))
            }
            Err(e) => e,
        };
    }

    // List (always immutable in Elle) → immutable string
    if args[0].is_empty_list() || args[0].is_pair() {
        return match args[0].list_to_vec() {
            Ok(elems) => match collect_byte_values(elems, ctx) {
                Ok(bytes) => (SIG_OK, ctx.string(bytes_to_hex_string(&bytes))),
                Err(e) => e,
            },
            Err(_) => type_error!(ctx, args[0], "seq->hex", "proper list"),
        };
    }

    type_error!(ctx, args[0], "seq->hex", "bytes, array, list, or integer")
}

/// Slice a sequence. Returns same type as input.
/// (slice coll start end)
///
/// Supports: bytes, @bytes, array, @array, list, string, @string.
/// Indices are 0-based, clamped to length. start >= end returns empty.
pub(crate) fn prim_slice(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let raw_start = match args[1].as_int() {
        Some(i) => i,
        None => {
            return (
                SIG_ERROR,
                ctx.error(
                    "type-error",
                    format!("slice: start must be integer, got {}", args[1].type_name()),
                ),
            )
        }
    };

    // If no end provided, use i64::MAX (will be clamped to len below)
    let raw_end = if args.len() == 2 {
        i64::MAX
    } else {
        match args[2].as_int() {
            Some(i) => i,
            None => {
                return (
                    SIG_ERROR,
                    ctx.error(
                        "type-error",
                        format!("slice: end must be integer, got {}", args[2].type_name()),
                    ),
                )
            }
        }
    };

    match seq_slice(&args[0], raw_start, raw_end, ctx) {
        Ok(v) => (SIG_OK, v),
        Err(e) => (SIG_ERROR, e),
    }
}

primitive! {
    "bytes" => prim_bytes {
        ret: RetType::Bytes,
        signal: Signal::errors(),
        arity: Arity::AtLeast(0),
        doc: "Create new immutable bytes. Accepts integers (0-255), or a single string, keyword or bytes.",
        category: "bytes",
        example: "(bytes 72 101 108 108 111)\n(bytes \"hello\")",
        effect: RegionEffect::Fresh,
        spec: Some(Spec::rest(&[], Mode::Borrowed, Kind::Fresh)),
    }
    "@bytes" => prim_bytes_mut {
        ret: RetType::MutableBytes,
        signal: Signal::errors(),
        arity: Arity::AtLeast(0),
        doc: "Create mutable bytes. Accepts integers (0-255), or a single string/keyword.",
        category: "bytes",
        example: "(@bytes 72 101 108 108 111)\n(@bytes \"hello\")",
        effect: RegionEffect::Funnel,
    }
    "seq->hex" => prim_seq_to_hex {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Convert bytes, @bytes, array, @array, list, or integer to a lowercase hex string. Mutable input (@bytes, @array) produces @string; all other input produces string. Integer input uses big-endian minimal-byte encoding (0 → \"00\"). Aliases: bytes->hex, bytes->hex-string.",
        params: &["x"],
        category: "bytes",
        example: "(seq->hex (bytes 72 101 108)) ;=> \"48656c\"\n(seq->hex [72 101 108]) ;=> \"48656c\"\n(seq->hex 255) ;=> \"ff\"",
        aliases: &["bytes->hex", "bytes->hex-string"],
        effect: RegionEffect::Fresh,
    }
    "slice" => prim_slice {
        signal: Signal::errors(),
        arity: Arity::Range(2, 3),
        doc: "Slice a sequence from start to end index. If end is omitted, slice to end of sequence. Returns same type as input. An immutable string or bytes answers a view over the source's own bytes, with no copy; the source stays alive as long as the slice does.",
        params: &["coll", "start", "end?"],
        category: "bytes",
        example: "(slice [1 2 3 4 5] 1 3)\n(slice \"hello\" 1)",
        effect: RegionEffect::Fresh,
        // Over an immutable string or bytes the fresh header is a view into
        // arg 0's pages, counted by the alloc scan; the embed lets the
        // ownership forest see the result hold that region
        // (docs/impl/region/effects.md).
        embeds: &[0],
    }
}
