// audited: 2026-11-29
//! `compile/lir` and `compile/kinds`: a unit's frozen LIR as Elle data, and every kind that data names.
//!
//! docs/spec/form.md

use crate::lir::code::form;
use crate::primitives::def::RegionEffect;
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_OK};
use crate::value::types::Arity;
use crate::value::Value;

primitive! {
    "compile/lir" => prim_compile_lir {
        signal: Signal::query_errors(),
        arity: Arity::Exact(2),
        doc: "Compile SOURCE (NAME for error spans) through the file front end and return each function of the unit as a struct in the data form (docs/spec/form.md): the entry function, then each closure in the order of its closure id. Each block lists its instructions, each instruction names its :kind and its fields, and :slots names the binding each local slot holds. Signals :compile-error on a source that does not compile.",
        params: &["source", "name"],
        category: "compile",
        example: r#"(compile/lir "(defn f [x] (+ x 1))" "<eval>")"#,
        // Both arguments are copied out to `&str`, and the answer is built
        // fresh, so nothing is stored. The query dispatch mints the answer
        // rather than this call's own region, so the result is unbounded:
        // `Opaque`, as `compile/dumps` is (docs/impl/region/effects.md).
        effect: RegionEffect::Opaque,
    }
    "compile/kinds" => prim_compile_kinds {
        signal: Signal::silent(),
        arity: Arity::Exact(0),
        doc: "Return every :kind compile/lir can give, as an array of keywords: each instruction kind of this implementation's LIR, then each terminator kind (docs/spec/form.md).",
        params: &[],
        category: "compile",
        example: r#"(compile/kinds)"#,
        effect: RegionEffect::Fresh,
    }
}

/// `(compile/lir source name)` — returns `SIG_QUERY`, and the VM's
/// `dispatch_compile_lir` compiles with its own symbol table.
fn prim_compile_lir(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    super::transform::source_query(ctx, args, "compile/lir")
}

/// `(compile/kinds)` — each kind is a keyword, so the array holds no heap
/// value but itself. The ctx records each spelling, as `compile/lir`'s form
/// does, because no source text spells most kinds.
fn prim_compile_kinds(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    _args: &[Value],
) -> (SignalBits, Value) {
    let kinds: Vec<Value> = form::kinds().iter().map(|k| ctx.keyword(k)).collect();
    (SIG_OK, ctx.array(kinds))
}
