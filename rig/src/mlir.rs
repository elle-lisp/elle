// audited: 2026-12-02
//! The `mlir/stats` primitive: the compiles the calling VM's MLIR tier has run, the rejected ones apart.
//!
//! rig/overview.md
//! docs/impl/mlir.md

use elle::primitives::ctx::NativeCtx;
use elle::primitives::def::{PrimitiveDef, RegionEffect};
use elle::runtime::Runtime;
use elle::signals::Signal;
use elle::value::fiber::{SignalBits, SIG_OK};
use elle::value::heap::TableKey;
use elle::value::types::Arity;
use elle::Value;
use std::collections::BTreeMap;

/// The calling VM's counts as `[compiles rejected]`. A build without the MLIR
/// tier has run none.
#[cfg(feature = "mlir")]
fn counts(ctx: &mut NativeCtx<'_>) -> [i64; 2] {
    let s = ctx.vm().mlir_stats();
    [s.compiles() as i64, s.rejected() as i64]
}

#[cfg(not(feature = "mlir"))]
fn counts(_ctx: &mut NativeCtx<'_>) -> [i64; 2] {
    [0; 2]
}

fn prim_mlir_stats(ctx: &mut NativeCtx<'_>, _args: &[Value]) -> (SignalBits, Value) {
    let counts = counts(ctx);
    let mut fields = BTreeMap::new();
    for (name, n) in ["compiles", "rejected"].into_iter().zip(counts) {
        // `keyword` records the spelling, which the user build's vocabulary
        // does not hold, so the struct prints its keys by name.
        let key = TableKey::from_value(&ctx.keyword(name)).expect("a keyword is a table key");
        fields.insert(key, Value::int(n));
    }
    (SIG_OK, ctx.struct_from(fields))
}

static MLIR_STATS: PrimitiveDef = PrimitiveDef {
    name: "mlir/stats",
    func: prim_mlir_stats,
    signal: Signal::ambient(),
    arity: Arity::Exact(0),
    doc: "Return the compiles this VM's MLIR tier has run as {:compiles :rejected}: how many, and how many produced no engine (rig/overview.md).",
    params: &[],
    category: "elle",
    example: "(mlir/stats)",
    effect: RegionEffect::Fresh,
    ..PrimitiveDef::DEFAULT
};

/// Register `mlir/stats` on `rt`, for compiled code and `eval` alike.
pub fn register(rt: &mut Runtime) {
    rt.register_primitive(&MLIR_STATS);
}
