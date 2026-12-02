// audited: 2026-12-01
//! The primitives that render a closure's compiled forms, and the two that read the primitive registry.
//!
//! docs/impl/jit.md
//!
//! A closure renders as bytecode, Cranelift IR, or its LIR control flow graph.

use crate::lir::code::form;
use crate::lir::Terminator;
use crate::primitives::def::RegionEffect;
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_ERROR, SIG_OK, SIG_QUERY};
use crate::value::heap::TableKey;
use crate::value::types::Arity;
use crate::value::Value;
use std::collections::BTreeMap;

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

/// Build the CFG struct from a closure's LIR.
fn flow_from_closure(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    closure: &crate::value::heap::Closure,
) -> (SignalBits, Value) {
    let lir = match closure.template.lir() {
        Some(lir) => lir,
        None => return (SIG_OK, Value::NIL),
    };

    // Build top-level struct
    let mut fields = BTreeMap::new();

    // :name
    fields.insert(
        TableKey::keyword("name"),
        match lir.name() {
            Some(n) => ctx.string(n),
            None => Value::NIL,
        },
    );

    // :doc
    fields.insert(
        TableKey::keyword("doc"),
        closure
            .template
            .doc()
            .map(|s| ctx.string(s))
            .unwrap_or(Value::NIL),
    );

    // :arity — use Display impl: "2", "1+", "2-4"
    fields.insert(
        TableKey::keyword("arity"),
        ctx.string(format!("{}", lir.arity())),
    );

    // :regs
    fields.insert(TableKey::keyword("regs"), Value::int(lir.num_regs() as i64));

    // :locals
    fields.insert(
        TableKey::keyword("locals"),
        Value::int(lir.num_locals() as i64),
    );

    // :entry
    fields.insert(TableKey::keyword("entry"), Value::int(lir.entry().0 as i64));

    // :blocks — array of block structs
    let blocks: Vec<Value> = lir
        .blocks()
        .map(|block| {
            let mut block_fields = BTreeMap::new();
            let terminator = block.terminator();
            let term_span = block.terminator_span();

            // :label
            block_fields.insert(
                TableKey::keyword("label"),
                Value::int(block.label().0 as i64),
            );

            // :instrs — array of Debug-formatted instruction strings
            let instrs: Vec<Value> = block
                .instrs()
                .map(|i| ctx.string(format!("{:?}", i)))
                .collect();
            block_fields.insert(TableKey::keyword("instrs"), ctx.array(instrs));

            // :display — array of compact human-readable instruction strings
            let display: Vec<Value> = block
                .instrs()
                .map(|i| ctx.string(format!("{}", i)))
                .collect();
            block_fields.insert(TableKey::keyword("display"), ctx.array(display));

            // :spans — array of "line:col" strings (nil for synthetic spans)
            let spans: Vec<Value> = block
                .nodes()
                .map(|n| {
                    let span = n.span();
                    if span.line == 0 {
                        Value::NIL
                    } else {
                        ctx.string(format!("{}:{}", span.line, span.col))
                    }
                })
                .collect();
            block_fields.insert(TableKey::keyword("spans"), ctx.array(spans));

            // :annotated — display strings with span annotations for CFG rendering
            let annotated: Vec<Value> = block
                .nodes()
                .map(|n| {
                    let base = format!("{}", n.instr());
                    let span = n.span();
                    if span.line == 0 {
                        ctx.string(base)
                    } else {
                        ctx.string(format!("{} @{}:{}", base, span.line, span.col))
                    }
                })
                .collect();
            block_fields.insert(TableKey::keyword("annotated"), ctx.array(annotated));

            // :term — Debug-formatted terminator string
            block_fields.insert(
                TableKey::keyword("term"),
                ctx.string(format!("{:?}", terminator)),
            );

            // :term-display — compact terminator string
            block_fields.insert(
                TableKey::keyword("term-display"),
                ctx.string(format!("{}", terminator)),
            );

            // :term-span — "line:col" string for the terminator (nil for synthetic)
            let term_span = if term_span.line == 0 {
                Value::NIL
            } else {
                ctx.string(format!("{}:{}", term_span.line, term_span.col))
            };
            block_fields.insert(TableKey::keyword("term-span"), term_span);

            // :term-kind — keyword identifying the terminator type
            block_fields.insert(
                TableKey::keyword("term-kind"),
                Value::keyword(&form::terminator(&terminator).kind),
            );

            // :edges — array of successor label ints
            let edges: Vec<Value> = match terminator {
                Terminator::Return(_) | Terminator::Unreachable => vec![],
                Terminator::Jump(label) => vec![Value::int(label.0 as i64)],
                Terminator::Branch {
                    then_label,
                    else_label,
                    ..
                } => {
                    vec![
                        Value::int(then_label.0 as i64),
                        Value::int(else_label.0 as i64),
                    ]
                }
                Terminator::Emit { resume_label, .. } => {
                    vec![Value::int(resume_label.0 as i64)]
                }
            };
            block_fields.insert(TableKey::keyword("edges"), ctx.array(edges));

            ctx.struct_from(block_fields)
        })
        .collect();

    fields.insert(TableKey::keyword("blocks"), ctx.array(blocks));

    (SIG_OK, ctx.struct_from(fields))
}

/// (fn/flow target) — return LIR control flow graph as structured data
///
/// Returns a struct with keys:
/// - :name — function name (string or nil)
/// - :arity — arity as string (for example "2", "1+", "2-4")
/// - :regs — number of virtual registers (int)
/// - :locals — number of local slots (int)
/// - :entry — entry block label (int)
/// - :blocks — array of block structs, each with:
///   - :label — block label (int)
///   - :instrs — array of instruction strings (Debug format)
///   - :display — array of compact instruction strings (Display format)
///   - :spans — array of "line:col" strings, same length as :display (nil for synthetic spans)
///   - :annotated — array of display strings with " @line:col" suffix (for CFG rendering)
///   - :term — terminator string (Debug format)
///   - :term-display — compact terminator string (Display format)
///   - :term-span — "line:col" string for the terminator (nil for synthetic)
///   - :term-kind — keyword: :return, :jump, :branch, :emit, or :unreachable
///   - :edges — array of successor label ints
///
/// Returns nil if the closure has no LIR (a native function, or LIR discarded).
/// Errors if argument is not a closure or fiber, or if the fiber is currently executing.
pub(crate) fn prim_fn_flow(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    if let Some(closure) = args[0].as_closure() {
        flow_from_closure(ctx, closure)
    } else if let Some(handle) = args[0].as_fiber() {
        match handle.try_with(|fiber| flow_from_closure(ctx, &fiber.closure)) {
            Some(result) => result,
            None => (
                SIG_ERROR,
                ctx.error(
                    "state-error",
                    "fn/flow: fiber is currently executing".to_string(),
                ),
            ),
        }
    } else {
        (
            SIG_ERROR,
            ctx.error(
                "type-error",
                "fn/flow: argument must be a closure or fiber".to_string(),
            ),
        )
    }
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
    "fn/flow" => prim_fn_flow {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Return the LIR control flow graph of a closure or fiber as structured data.",
        params: &["closure-or-fiber"],
        category: "fn",
        example: "(fn/flow (fn (x y) (+ x y)))",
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
