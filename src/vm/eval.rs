// audited: 2026-12-30
//! Runtime eval instruction handler.
//!
//! Compiles and executes a datum (quoted value) at runtime.
//! The expression is compiled in an environment seeded from the primitives,
//! the prelude, the standard library and the bindings an embedder registers.
//! When the optional env argument is a non-nil struct, its symbol-keyed
//! entries become additional immutable bindings.
//!
//! docs/impl/region/park.md

use crate::error::LError;
use crate::hir::{Analyzer, BindingArena};
use crate::lir::{Emitter, Lowerer};
use crate::symbol::SymbolTable;
use crate::syntax::{Span, Syntax};
use crate::value::heap::TableKey;
use crate::value::{Value, SIG_ERROR, SIG_HALT, SIG_OK};
use std::collections::HashMap;
use std::rc::Rc;

use super::core::VM;

/// Why an eval answered no value: its datum did not compile, which a program
/// catches as a `:compile-error` (src/error/overview.md), or the eval refused
/// to run it.
enum Failure {
    Compile(LError),
    Refused(String),
}

impl From<LError> for Failure {
    fn from(err: LError) -> Self {
        Failure::Compile(err)
    }
}

/// Handle the Eval instruction from the dispatch loop.
///
/// Reaches this instance's symbol table through the driving VM (`vm.symbols_ptr`,
/// set by `RuntimeCore`). A bare VM with no `RuntimeCore` has none, and
/// `(eval …)` then errors (it needs a `Runtime`).
pub(crate) fn handle_eval_instruction(vm: &mut VM) {
    let expr_value = vm
        .fiber
        .stack
        .pop()
        .expect("VM bug: Stack underflow on eval (expr)");
    // Pop the env argument from the stack (bytecode always pushes two
    // operands for Eval).
    let env_value = vm
        .fiber
        .stack
        .pop()
        .expect("VM bug: Stack underflow on eval (env)");

    // This instance's symbol table, reached through the driving VM. Raw deref so
    // it sits beside the `&mut vm` passed to `eval_inner`.
    let symbols_ptr = vm.symbols_ptr;
    if symbols_ptr.is_null() {
        let err = vm.escaping_error(
            "eval-error",
            "eval: symbol table not available (eval requires a Runtime instance)",
        );
        vm.fiber.signal = Some((SIG_ERROR, err));
        vm.fiber.stack.push(Value::NIL);
        return;
    }
    let symbols = unsafe { &mut *symbols_ptr };

    match eval_inner(vm, expr_value, env_value, symbols) {
        Ok(result) => {
            vm.fiber.stack.push(result);
        }
        Err(failure) => {
            let err = match failure {
                Failure::Compile(err) => {
                    crate::primitives::ctx::Alloc::new(vm.heap()).error_from("compile-error", &err)
                }
                Failure::Refused(msg) => vm.escaping_error("eval-error", msg),
            };
            vm.fiber.signal = Some((SIG_ERROR, err));
            vm.fiber.stack.push(Value::NIL);
        }
    }
}

fn eval_inner(
    vm: &mut VM,
    expr_value: Value,
    env_value: Value,
    symbols: &mut SymbolTable,
) -> Result<Value, Failure> {
    // This eval is one compilation unit, so it gets one working syntax arena,
    // released once the form has run (docs/impl/syntax.md). Every path out of
    // `eval_in_arena` comes back here, which frees it.
    let heap_ptr = vm.heap_ptr;
    let arena = crate::syntax::SyntaxArena::mint(unsafe { &mut *heap_ptr });
    let out = eval_in_arena(vm, arena, expr_value, env_value, symbols);
    unsafe { (*heap_ptr).decref_region_if_present(arena.region()) };
    out
}

fn eval_in_arena(
    vm: &mut VM,
    arena: crate::syntax::SyntaxArena,
    expr_value: Value,
    env_value: Value,
    symbols: &mut SymbolTable,
) -> Result<Value, Failure> {
    // Convert value to Syntax
    let span = Span::synthetic();
    let syntax = Syntax::from_value(&arena, &expr_value, symbols, span)?;

    // The runtime `eval` instruction compiles against the owning instance's
    // compile context. The form is analyzed against the full compile metadata,
    // the bindings an embedder registers among them, as a file is; lowering and
    // macro bodies read the macro-body metadata. Cloned upfront so the rest of
    // this function can use `vm` freely.
    let Some((core_env, eval_meta, meta, graft)) = vm.compile_ctx().map(|c| {
        (
            c.core_env(),
            c.primitive_meta().clone(),
            c.meta().clone(),
            c.graft(),
        )
    }) else {
        return Err(Failure::Refused(
            "eval: no compile context (eval requires a Runtime instance)".to_string(),
        ));
    };

    // Get-or-create Expander (cached on VM). A fresh one inherits the
    // instance's core env and macro-body `eval_meta` so transformer bodies in
    // the evaluated code compile.
    let mut expander = match vm.eval_expander.take() {
        Some(e) => e,
        None => {
            let mut e = crate::syntax::Expander::on_vm(vm);
            e.core_env = core_env;
            e.set_eval_meta(eval_meta.clone());
            e
        }
    };
    // Point the cached expander at THIS eval's working arena; each of its
    // macros lives in a region of its own, which its handle holds. A macro
    // body it compiles grafts as this form does.
    expander.set_arena(arena);
    expander.set_graft(graft);

    // Save the caller's stack before macro expansion. load_prelude and
    // expand both execute VM bytecode (via eval_syntax → vm.execute)
    // which shares the same fiber stack. Without saving, macro expansion
    // overwrites the caller's local variable slots — corrupting cells
    // that hold destructured bindings.
    let saved_stack = std::mem::take(&mut vm.fiber.stack);

    // Load prelude if this is a fresh expander
    if !expander.has_macros() {
        match expander.load_prelude(symbols, vm) {
            Ok(_) => {}
            Err(e) => {
                vm.fiber.stack = saved_stack;
                vm.eval_expander = Some(expander);
                return Err(Failure::Compile(e));
            }
        }
    }

    // The datum is a unit of its own: the counts this expander ran up for
    // earlier evals do not reach it.
    expander.begin_unit(crate::syntax::UnitTag::of(
        "<eval>",
        std::slice::from_ref(&syntax),
    ));
    let expanded = match expander.expand(syntax, symbols, vm) {
        Ok(e) => e,
        Err(e) => {
            vm.fiber.stack = saved_stack;
            vm.eval_expander = Some(expander);
            return Err(Failure::Compile(e));
        }
    };

    // Restore the caller's stack after macro expansion
    vm.fiber.stack = saved_stack;

    // Put Expander back
    vm.eval_expander = Some(expander);

    // Extract env bindings before creating the analyzer (avoids borrow conflict)
    let env_map = if !env_value.is_nil() {
        Some(extract_env_bindings(env_value, symbols)?)
    } else {
        None
    };

    // Analyze
    let mut arena = BindingArena::new();
    let mut analyzer = Analyzer::new_with_primitives(
        symbols,
        &mut arena,
        meta.signals.clone(),
        meta.arities.clone(),
    );
    analyzer.bind_primitives(&meta);
    if let Some(exp) = vm.eval_expander.as_mut() {
        analyzer.set_macro_calls(exp.take_macro_calls());
        if !exp.core_env.is_empty() {
            analyzer.bind_compile_time_env(&exp.core_env, true);
        }
    }
    if let Some(ref env_map) = env_map {
        analyzer.bind_compile_time_env(env_map, false);
    }

    let mut analysis = analyzer.analyze(&expanded)?;
    // Recoverable analysis errors (undefined variables, signal mismatches)
    // accumulate as poison nodes; unreported they reach the lowerer and die
    // as "internal: error poison node in lowerer".
    if let Some(err) = analysis.errors.first() {
        return Err(err.clone().into());
    }
    let prim_values = analyzer.primitive_values().clone();
    drop(analyzer);

    // Regularize and lower with the types, as `compile` does.
    let types =
        crate::hir::regularize(&mut analysis.hir, &mut arena, symbols, &prim_values, graft)?;

    // Lower
    let pc = crate::lir::intrinsics::PrimitiveClassification::new(&eval_meta);
    let region_info =
        crate::hir::analyze_regions_with(&analysis.hir, &arena, pc.call_classification.clone());
    let mut lowerer = Lowerer::new(&arena)
        .with_heap(unsafe { &mut *vm.heap_ptr })
        .with_primitive_classification(pc)
        .with_primitive_values(prim_values)
        .with_symbols(symbols)
        .with_region_info(region_info)
        .with_type_info(types);
    let lir_module = lowerer.lower(&analysis.hir).map_err(LError::from)?;

    // Emit into a code region on the heap that runs the form.
    let code_arena = crate::value::CodeArena::mint(vm.heap());
    let mut emitter = Emitter::new(code_arena);
    let bytecode = emitter.emit_module(&lir_module).bytecode;
    let unit = crate::value::CodeUnit::new(code_arena, bytecode);

    // Execute. The entry payload carries the function's builder-idiom merge
    // metadata, so the alloc dispatch mint-or-reuses merged slots
    // (docs/impl/region/merging.md). The unit is held until the run ends,
    // because the entry's `Code` takes no reference of its own.
    let code = unit.entry().code();
    let empty_env = Rc::new(vec![]);

    // Drive the evaluated code, including any nested fiber/resume SIG_SWITCH
    // trampoline, to completion — see VM::run_thunk_to_completion.
    let depth = vm.fiber.param_depth();
    let bits = vm.run_thunk_to_completion(&code, &empty_env);

    match bits {
        SIG_OK => {
            let (_, value) = vm.fiber.signal.take().unwrap_or((SIG_OK, Value::NIL));
            Ok(value)
        }
        b if b.intersects(SIG_ERROR) && !b.intersects(SIG_HALT) => {
            // The error parked the evaluated code's chain, which eval cannot
            // hold either, so it ends here before eval raises at its own call.
            vm.discard_hosted_error(bits, depth);
            let (_, err_value) = vm.fiber.signal.take().unwrap_or((SIG_ERROR, Value::NIL));
            Err(Failure::Refused(vm.format_error_with_location(err_value)))
        }
        _ => {
            // eval cannot hold a park of the code it ran, so it refuses it and
            // raises at its own call.
            vm.refuse_hosted_park(bits, depth);
            Err(Failure::Refused(format!(
                "eval: unexpected signal: {}",
                bits
            )))
        }
    }
}

/// Extract symbol-keyed entries from a struct value into a name→value map
/// suitable for `bind_compile_time_env`.
fn extract_env_bindings(
    env_value: Value,
    symbols: &SymbolTable,
) -> Result<HashMap<String, Value>, Failure> {
    // Try immutable struct first, then mutable struct
    if let Some(entries) = env_value.as_struct() {
        let mut map = HashMap::new();
        for (key, value) in entries {
            if let TableKey::Symbol(sym_id) = key {
                if let Some(name) = symbols.name(*sym_id) {
                    map.insert(name.to_string(), *value);
                }
            }
            // Non-symbol keys (keywords, ints, etc.) are silently skipped
        }
        return Ok(map);
    }
    if let Some(entries) = env_value.struct_mut_read() {
        let mut map = HashMap::new();
        for (key, value) in entries.iter() {
            if let TableKey::Symbol(sym_id) = key {
                if let Some(name) = symbols.name(*sym_id) {
                    map.insert(name.to_string(), *value);
                }
            }
        }
        return Ok(map);
    }
    Err(Failure::Refused(format!(
        "eval: env argument must be a struct or nil, got {}",
        env_value.type_name()
    )))
}
