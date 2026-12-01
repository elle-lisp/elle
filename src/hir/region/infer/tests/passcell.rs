// audited: 2026-12-01
//! A captured binding a loop binds takes a compiled cell, minted and released on each pass.
//!
//! docs/impl/region/cells.md

use super::*;
use crate::value::SymbolId;

/// The regions the solver gives the binding named `name`: whether some scope
/// mints a compiled cell for it, and whether it holds an env-cell placeholder.
fn cell_kind(source: &str, name: &str) -> (bool, bool) {
    let mut symbols = SymbolTable::new();
    let (hir, arena) = compile_fhir(source, &mut symbols);
    let info = analyze_regions(&hir, &arena);
    let named = |b: &Binding| symbols.name(arena.get(*b).name) == Some(name);
    let compiled = info
        .begin_cell_regions
        .values()
        .flatten()
        .any(|(b, _)| named(b));
    let env = info.binding_source_regions.iter().any(|(b, regions)| {
        named(b)
            && regions
                .iter()
                .any(|r| info.cell_release_regions.contains(r))
    });
    (compiled, env)
}

/// Inside a function, closures made on two passes must not share one cell.
/// An env cell is minted once per activation, so a loop that binds the
/// captured local takes a compiled cell, as top-level code does.
///
/// The counter-factual: the `let` and the `var` keep the env cell, and the
/// closure of every pass reads and writes the cell of the last.
#[test]
fn a_captured_binding_a_loop_binds_takes_a_compiled_cell() {
    let shapes = [
        "(defn go [] (def @i 0) \
           (while (%lt i 2) \
             (let [@s i] (let [cl (fn [] (assign s (%add s 1)) s)] (cl))) \
             (assign i (%add i 1))) \
           i)",
        "(defn go [] (def @i 0) \
           (while (%lt i 2) \
             (def @s i) \
             (def cl (fn [] (assign s (%add s 1)) s)) \
             (cl) \
             (assign i (%add i 1))) \
           i)",
    ];
    for source in shapes {
        let (compiled, env) = cell_kind(source, "s");
        assert!(
            compiled,
            "a loop binds `s`, so it takes a compiled cell: {source}"
        );
        assert!(!env, "`s` takes no env cell: {source}");
    }
}

/// A lambda that a loop builds is called once per call, and a binding in its
/// body is bound once per call. The loop's mark stops at the lambda.
///
/// The counter-factual: the mark crosses the function boundary, and the inner
/// binding's cell moves to the stack of a function no pass re-enters.
#[test]
fn a_binding_in_a_lambda_a_loop_builds_keeps_the_env_cell() {
    let source = "(defn go [] (def @i 0) \
                    (while (%lt i 2) \
                      (def mk (fn [] (let [@s i] (fn [] (assign s (%add s 1)) s)))) \
                      (mk) \
                      (assign i (%add i 1))) \
                    i)";
    let (compiled, env) = cell_kind(source, "s");
    assert!(env, "`s` is bound once per call of `mk`, in an env cell");
    assert!(!compiled, "`s` takes no compiled cell");
}

/// The post-order index of the release of the cell of the binding `name`, the
/// interval of the loop around it, and the index of the `recur` that ends the
/// pass.
fn pass_cell_placement(source: &str, name: &str) -> (u32, (u32, u32), u32) {
    let mut symbols = SymbolTable::new();
    let (hir, arena) = compile_fhir(source, &mut symbols);
    let info = analyze_regions(&hir, &arena);
    let cell = info
        .begin_cell_regions
        .values()
        .flatten()
        .find(|(b, _)| symbols.name(arena.get(*b).name) == Some(name))
        .map(|&(_, r)| r)
        .unwrap_or_else(|| panic!("`{name}` must take a compiled cell: {source}"));
    let decref = info
        .region_data
        .get(&cell)
        .map(|d| d.decref_point)
        .expect("the cell region must have a release point");
    let order = crate::hir::liveness::compute_order(&hir);
    let ord = |id: HirId| order.get(&id).copied().unwrap_or(0);
    let lp = *find_loops(&hir).first().expect("a loop");
    let recur = find_first(&hir, |h| matches!(h.kind, HirKind::Recur { .. })).expect("a recur");
    (
        ord(decref),
        (order.low(&lp).unwrap_or(0), ord(lp)),
        ord(recur),
    )
}

/// A `def` in a loop body mints its cell in the `Begin` that holds the pass,
/// and functionalization ends that `Begin` with the `recur`. The lowerer emits
/// a node's releases after the node, so a release at that `Begin` follows the
/// jump back and never runs.
///
/// The counter-factual: the cell takes the `Begin`'s own node as its base, and
/// every pass leaks the cell and the content it holds.
#[test]
fn a_pass_cell_is_released_before_the_jump_back() {
    let shapes = [
        "(def @acc 0) (def @i 0) \
         (while (%lt i 2) \
           (def @s (%pair i nil)) \
           (assign acc ((fn [] (%first s)))) \
           (assign i (%add i 1))) \
         acc",
        "(defn go [] (def @acc 0) (def @i 0) \
           (while (%lt i 2) \
             (def @s (%pair i nil)) \
             (assign acc ((fn [] (%first s)))) \
             (assign i (%add i 1))) \
           acc)",
    ];
    for source in shapes {
        let (at, (lo, hi), recur) = pass_cell_placement(source, "s");
        assert!(
            lo <= at && at < hi,
            "the cell is minted on each pass, so its release stays in the loop \
             [{lo}, {hi}), got {at}: {source}",
        );
        assert!(
            at < recur,
            "the release must run before the recur at {recur}, got {at}: {source}",
        );
    }
}

/// A captured binding is never a reassigned local, whatever writes it. The
/// walk records a captured binding's writes as the cell's, so a compiled cell
/// never takes the slot rule of a reassigned local, and a binder may route its
/// slot as a plain stack local before the init (`allocate_compiled_cell_slot`).
///
/// The counter-factual: the walk records a captured binding's writes in
/// `local_reassigns`, and the cell's slot joins `reassigned_local_slots`.
#[test]
fn a_reassigned_pass_cell_is_no_reassigned_local() {
    let shapes = [
        "(defn go [] (def @i 0) \
           (while (%lt i 2) \
             (let [@s (%pair i nil)] \
               (assign s (%pair 7 nil)) \
               (let [cl (fn [] (%first s))] (cl))) \
             (assign i (%add i 1))) \
           i)",
        "(defn go [] (def @i 0) \
           (while (%lt i 2) \
             (def @s (%pair i nil)) \
             (assign s (%pair 7 nil)) \
             (def cl (fn [] (%first s))) \
             (cl) \
             (assign i (%add i 1))) \
           i)",
        "(def @i 0) \
         (while (%lt i 2) \
           (let [@s (%pair i nil)] \
             (assign s (%pair 7 nil)) \
             (let [cl (fn [] (%first s))] (cl))) \
           (assign i (%add i 1))) \
         i",
    ];
    for source in shapes {
        let (compiled, _) = cell_kind(source, "s");
        assert!(
            compiled,
            "precondition: `s` takes a compiled cell: {source}"
        );
        let (hir, arena, info) = pipeline(source);
        let written: Vec<Binding> = find_reassign_sites(&hir)
            .into_iter()
            .map(|(_, b)| b)
            .filter(|b| arena.get(*b).name == SymbolId::of("s"))
            .collect();
        assert!(
            !written.is_empty(),
            "precondition: the pass writes `s`: {source}"
        );
        for b in written {
            assert!(
                arena.get(b).needs_capture(),
                "precondition: `s` is captured: {source}"
            );
            assert!(
                !info.reassigned_local_bindings.contains(&b),
                "a captured `s` is no reassigned local: {source}"
            );
        }
    }
}
