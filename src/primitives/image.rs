// audited: 2026-11-30
//! `image/encode` and `image/decode`: a value's image as bytes, and bytes hydrated back into a value.
//!
//! docs/impl/send/bytes.md
//! docs/impl/region/effects.md

use crate::image::ImageError;
use crate::primitives::ctx::NativeCtx;
use crate::primitives::def::RegionEffect;
use crate::signals::Signal;
use crate::symbol::SymbolTable;
use crate::value::fiber::{SignalBits, SIG_ERROR, SIG_OK};
use crate::value::types::Arity;
use crate::value::Value;

/// The `:image-error` a refusal raises, whose `:cause` a program reads in
/// place of the message.
fn refused(
    ctx: &mut NativeCtx<'_>,
    name: &str,
    e: ImageError,
    encoding: bool,
) -> (SignalBits, Value) {
    let cause = ctx.keyword(e.cause(encoding));
    crate::rich_error!(ctx, "image-error", format!("{name}: {e}"), cause = cause)
}

/// `(image/encode value)`: the image of VALUE's graph under the bytes column,
/// as bytes in this call's region.
fn prim_encode(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    let empty = SymbolTable::new();
    // SAFETY: a non-null `symbols_ptr` names the memo of the instance that
    // runs this call, which outlives the call.
    let memo = unsafe { ctx.vm().symbols_ptr.as_ref() }.unwrap_or(&empty);
    match crate::image::encode(ctx.heap_mut(), memo, args[0]) {
        Ok(bytes) => (SIG_OK, ctx.bytes(bytes)),
        Err(e) => refused(ctx, "image/encode", e, true),
    }
}

/// `(image/decode bytes)`: hydrate BYTES, and hand the caller the root with
/// its region's one reference.
fn prim_decode(ctx: &mut NativeCtx<'_>, args: &[Value]) -> (SignalBits, Value) {
    let bytes = match args[0].as_bytes() {
        Some(b) => b.to_vec(),
        None => match args[0].bytes_mut_read() {
            Some(b) => b.to_vec(),
            None => {
                let msg = format!("image/decode: expected bytes, got {}", args[0].type_name());
                return (SIG_ERROR, ctx.error("type-error", msg));
            }
        },
    };
    let mut empty = SymbolTable::new();
    // SAFETY: as in `prim_encode`.
    let memo = unsafe { ctx.vm().symbols_ptr.as_mut() }.unwrap_or(&mut empty);
    match crate::image::decode(ctx.heap_mut(), memo, &bytes) {
        // An immediate root's region holds no page, and nothing would ever
        // release the reference this call hands along with it.
        Ok(h) if !h.root.is_heap() => {
            ctx.heap_mut().decref_region_if_present(h.region);
            (SIG_OK, h.root)
        }
        Ok(h) => (SIG_OK, h.root),
        Err(e) => refused(ctx, "image/decode", e, false),
    }
}

primitive! {
    "image/encode" => prim_encode {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Answer the image of VALUE's graph as bytes, which image/decode hydrates in any process of this build. A value the bytes cannot carry raises :image-error with :cause :unsendable: a mutable store, an assigned capture cell, a parameter made after boot, a channel half, a fiber or a port among others.",
        params: &["value"],
        category: "image",
        example: "(image/decode (image/encode [1 \"two\" :three])) #=> [1 \"two\" :three]",
        effect: RegionEffect::Fresh,
    }
    "image/decode" => prim_decode {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Hydrate the image BYTES holds, which image/encode wrote in a process of this build, and answer its value. Bytes another build wrote raise :image-error with :cause :fingerprint, and bytes that are no image :cause :corrupt. Decoding trusts its input as loading a shared library does.",
        params: &["bytes"],
        category: "image",
        example: "(image/decode (image/encode {:a 1})) #=> {:a 1}",
        // The root lives in the region the hydration minted, which is neither
        // this call's nor the argument's, and the call hands its one
        // reference to the caller (docs/impl/send/bytes.md).
        effect: RegionEffect::Opaque,
        result_minted: true,
    }
}
