// audited: 2026-12-21
//! The IEEE 754 bit patterns: `math/f32-bits` and `math/f64-bits` read a
//! number's bits as an integer, and each `-from-bits` reads them back.
//!
//! docs/stdlib.md
//!
//! `tests/lang/prim-math.lisp` pins them.

use super::special::require_number;
use crate::primitives::def::RegionEffect;
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_OK};
use crate::value::types::Arity;
use crate::value::Value;

pub(crate) fn prim_f32_bits(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    match require_number("math/f32-bits", &args[0], ctx) {
        Ok(f) => (SIG_OK, Value::int((f as f32).to_bits() as i64)),
        Err(e) => e,
    }
}

pub(crate) fn prim_f32_from_bits(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    match args[0].as_int() {
        Some(i) => (SIG_OK, Value::float(f32::from_bits(i as u32) as f64)),
        None => type_error!(ctx, args[0], "math/f32-from-bits", "int"),
    }
}

pub(crate) fn prim_f64_bits(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    match require_number("math/f64-bits", &args[0], ctx) {
        Ok(f) => (SIG_OK, Value::int(f.to_bits() as i64)),
        Err(e) => e,
    }
}

pub(crate) fn prim_f64_from_bits(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    match args[0].as_int() {
        Some(i) => (SIG_OK, Value::float(f64::from_bits(i as u64))),
        None => type_error!(ctx, args[0], "math/f64-from-bits", "int"),
    }
}

primitive! {
    "math/f32-bits" => prim_f32_bits {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Return the IEEE 754 f32 bit pattern of a number as an integer.",
        params: &["x"],
        category: "math",
        example: "(math/f32-bits 1.0)",
        effect: RegionEffect::Immediate,
    }
    "math/f32-from-bits" => prim_f32_from_bits {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Reinterpret an integer as an IEEE 754 f32 bit pattern.",
        params: &["bits"],
        category: "math",
        example: "(math/f32-from-bits 1065353216)",
        effect: RegionEffect::Immediate,
    }
    "math/f64-bits" => prim_f64_bits {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Return the IEEE 754 f64 bit pattern of a number as an integer. A float with its sign bit set gives a negative integer. The inverse of math/f64-from-bits, so a NaN keeps its payload.",
        params: &["x"],
        category: "math",
        example: "(math/f64-bits 1.0) #=> 4607182418800017408",
        effect: RegionEffect::Immediate,
    }
    "math/f64-from-bits" => prim_f64_from_bits {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Reinterpret an integer as an IEEE 754 f64 bit pattern. Every 64-bit integer names one float or one NaN.",
        params: &["bits"],
        category: "math",
        example: "(math/f64-from-bits 4607182418800017408) #=> 1.0",
        effect: RegionEffect::Immediate,
    }
}
