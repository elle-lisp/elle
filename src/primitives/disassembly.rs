// audited: 2026-12-20
//! The primitives that render a closure's compiled forms, and the two that read the primitive registry.
//!
//! docs/impl/jit.md
//!
//! A closure renders as bytecode or as Cranelift IR. `compile/lir` reads its LIR
//! (docs/spec/form.md).

use crate::primitives::def::RegionEffect;
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_ERROR, SIG_OK, SIG_QUERY};
use crate::value::types::Arity;
use crate::value::Value;

/// (vm/list-primitives) or (vm/list-primitives :category) — list registered names
///
/// Returns a sorted list of symbols. With no arguments, returns all names.
/// With a category keyword or string, filters by category (for example :math, or :"special form").
pub(crate) fn prim_list_primitives(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let filter = if args.is_empty() { Value::NIL } else { args[0] };
    (
        SIG_QUERY,
        ctx.pair(Value::keyword("list-primitives"), filter),
    )
}

/// (vm/primitive-meta name) — get structured metadata for a primitive
///
/// Returns a struct with keys :name, :doc, :params, :category, :example,
/// :arity, :signal, :aliases and :bits.
/// Returns nil if the primitive is not found.
pub(crate) fn prim_primitive_meta(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    (
        SIG_QUERY,
        ctx.pair(Value::keyword("primitive-meta"), args[0]),
    )
}

/// (fn/disasm closure) — disassemble bytecode as array of strings
pub(crate) fn prim_disbit(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    if let Some(closure) = args[0].as_closure() {
        let mut lines = crate::compiler::disassemble_lines(closure.template.bytecode());
        for (i, c) in closure.template.constants().iter().enumerate() {
            lines.push(format!("const[{}] = {:?}", i, c));
        }
        (
            SIG_OK,
            ctx.array_mut(lines.into_iter().map(|s| ctx.string(s)).collect::<Vec<_>>()),
        )
    } else {
        (
            SIG_ERROR,
            ctx.error(
                "type-error",
                "disbit: argument must be a closure".to_string(),
            ),
        )
    }
}

/// (fn/disasm-jit closure) — render the Cranelift IR the JIT emits for a
/// closure, as an array of strings.
///
/// Translates fresh rather than reading the cache, so the answer does not
/// depend on whether the closure is compiled. Answers nil where there is
/// nothing to render: no LIR on the closure, or a translation the JIT refuses.
pub(crate) fn prim_disjit(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    #[cfg(feature = "jit")]
    if let Some(closure) = args[0].as_closure() {
        let lir = match closure.template.lir() {
            Some(lir) => lir,
            None => return (SIG_OK, Value::NIL),
        };
        let compiler = match crate::jit::JitCompiler::for_process() {
            Ok(c) => c,
            Err(_) => return (SIG_OK, Value::NIL),
        };
        match compiler.clif_text(&lir, crate::jit::ChildTable::of(&closure.template)) {
            Ok(lines) => {
                return (
                    SIG_OK,
                    ctx.array_mut(lines.into_iter().map(|s| ctx.string(s)).collect::<Vec<_>>()),
                )
            }
            Err(_) => return (SIG_OK, Value::NIL),
        }
    }
    #[cfg(not(feature = "jit"))]
    if args[0].as_closure().is_some() {
        return (SIG_OK, Value::NIL);
    }
    (
        SIG_ERROR,
        ctx.error(
            "type-error",
            "disjit: argument must be a closure".to_string(),
        ),
    )
}

// Declarative primitive definitions for disassembly operations.
primitive! {
    "fn/disasm" => prim_disbit {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Disassemble a closure's bytecode into a mutable array of instruction strings, followed by its constants.",
        params: &["closure"],
        category: "fn",
        example: "(fn/disasm (fn (x) x))",
        aliases: &["disbit", "fn/disbit"],
        effect: RegionEffect::Fresh,
    }
    "fn/disasm-jit" => prim_disjit {
        signal: Signal::ambient_errors(),
        arity: Arity::Exact(1),
        doc: "Render the Cranelift IR the JIT emits for a closure, or nil if it has none.",
        params: &["closure"],
        category: "fn",
        example: "(fn/disasm-jit (fn (x) x))",
        aliases: &["disjit", "fn/disjit"],
        effect: RegionEffect::Fresh,
    }
    "vm/list-primitives" => prim_list_primitives {
        signal: Signal::query_errors(),
        arity: Arity::Range(0, 1),
        doc: "List registered names as a sorted list of symbols. Optional category filter.",
        params: &["category?"],
        category: "meta",
        example: "(vm/list-primitives)\n(vm/list-primitives :math)\n(vm/list-primitives :\"special form\")",
        aliases: &["list-primitives"],
        effect: RegionEffect::Fresh,
    }
    "vm/primitive-meta" => prim_primitive_meta {
        signal: Signal::query_errors(),
        arity: Arity::Exact(1),
        doc: "Get a primitive's metadata as a struct: :name, :doc, :params, :category, :example, :arity, :aliases, :bits, the keyword set of the signal bits it declares, and :signal, the same bits as text, or \"silent\" for none.",
        params: &["name"],
        category: "meta",
        example: "(get (vm/primitive-meta \"first\") :name) #=> \"first\"",
        aliases: &["primitive-meta"],
        effect: RegionEffect::Fresh,
    }
}
