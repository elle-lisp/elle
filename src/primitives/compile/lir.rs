// audited: 2026-12-20
//! `compile/lir` and `compile/kinds`: a closure's or a unit's frozen LIR as Elle data, and every kind that data names.
//!
//! docs/spec/form.md

use crate::lir::code::form;
use crate::primitives::def::RegionEffect;
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_ERROR, SIG_OK, SIG_QUERY};
use crate::value::types::Arity;
use crate::value::Value;

primitive! {
    "compile/lir" => prim_compile_lir {
        signal: Signal::query_errors(),
        arity: Arity::Range(1, 2),
        doc: "Return each function of CLOSURE as a struct in the data form (docs/spec/form.md): the closure's own function, then each function it makes at any depth, in the order of closure id. Nil for a closure that carries no LIR. Given SOURCE and NAME, compile SOURCE through the file front end, NAME naming it in error spans, and return the entry function, then each closure in the order of its closure id. Each block lists its instructions, each instruction names its :kind and its fields, and :slots names the binding each local slot holds. Signals :compile-error on a source that does not compile.",
        params: &["closure-or-source", "name?"],
        category: "compile",
        example: r#"(compile/lir (fn [x] (+ x 1)))
(compile/lir "(defn f [x] (+ x 1))" "<eval>")"#,
        // The answer is built fresh, and stores no argument: a source is
        // copied out to `&str`, and a closure is read. The query dispatch mints the answer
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

/// `(compile/lir closure)` and `(compile/lir source name)` — return
/// `SIG_QUERY`, and the VM's `dispatch_compile_lir` answers with its own symbol
/// table.
fn prim_compile_lir(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let prim = "compile/lir";
    match args {
        [closure] if closure.as_closure().is_some() => (
            SIG_QUERY,
            ctx.pair(Value::keyword(prim), ctx.list(args.to_vec())),
        ),
        [other] => {
            let got = other.type_name();
            let msg = format!("{prim}: a single argument must be a closure, got {got}");
            (SIG_ERROR, ctx.error("type-error", msg))
        }
        _ => super::transform::source_query(ctx, args, prim),
    }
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
