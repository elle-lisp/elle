// audited: 2026-11-29
//! The lowerer's unit tests, and the helpers that lower a source and read back the frozen functions it answers.
//!
//! docs/impl/lir.md
//! src/lir/lower/regions.md

use super::*;
use crate::lir::{FrozenModule, InstrRef, LirOwned};
use crate::syntax::Span;
use crate::value::fiberheap::FiberHeap;

fn make_span() -> Span {
    Span::new(0, 0, 1, 1)
}

/// A heap for one test's lowerer to build on, leaked so a `Lowerer<'static>`
/// can borrow it.
fn test_heap() -> &'static mut FiberHeap {
    Box::leak(Box::new(FiberHeap::new()))
}

// ── Region-lifecycle emission tests ──────────────────────────────

/// Build a fully-configured `Lowerer` plus the analyzed HIR for `source`
/// (wrapped in the stub letrec), stopping just before `lower`. Tests that
/// inspect lowerer state (e.g. `decrefs_by_decref_point`) use this directly;
/// `compile_to_lir` drives it through `lower`.
fn make_lowerer(source: &str) -> (Lowerer<'static>, crate::hir::Hir) {
    make_lowerer_with(source, |_, _| {})
}

/// Like [`make_lowerer`], but lets the caller MUTATE the computed `RegionInfo`
/// before it reaches the Lowerer — the injection seam for emit-contract tests
/// that need an edge the inference does not produce for any shape (an upvalue
/// capture-adopt edge: a region-rooted upvalue owner is refused on the lifetime
/// obligation, and the admitting owner is the activation/fiber node — see
/// docs/impl/region/adopt.md).
fn make_lowerer_with(
    source: &str,
    mutate: impl FnOnce(&mut crate::hir::region::RegionInfo, &crate::hir::Hir),
) -> (Lowerer<'static>, crate::hir::Hir) {
    use crate::hir::testkit::{HirFixture, STUBS_RETURNING_ARGS};
    use crate::symbol::SymbolTable;

    // Both leaked so the `Lowerer<'static>` this returns can borrow them: the
    // tests keep the lowerer past any scope they could live in. The symbol
    // table spells the name a `def`- or `letrec`-bound lambda carries.
    let symbols = Box::leak(Box::new(SymbolTable::new()));
    let arena = Box::leak(Box::new(crate::hir::BindingArena::new()));
    let built = HirFixture::new()
        .stubs(STUBS_RETURNING_ARGS)
        .build_into(source, arena, symbols);

    let pc = crate::lir::intrinsics::PrimitiveClassification::new(&built.meta);
    let mut region_info =
        crate::hir::analyze_regions_with(&built.hir, arena, pc.call_classification.clone());
    mutate(&mut region_info, &built.hir);
    let lowerer = Lowerer::new(arena)
        .with_heap(test_heap())
        .with_primitive_classification(pc)
        .with_primitive_values(built.primitive_values)
        .with_region_info(region_info)
        .with_symbols(symbols);
    (lowerer, built.hir)
}

fn compile_to_lir(source: &str) -> FrozenModule {
    let (mut lowerer, hir) = make_lowerer(source);
    lowerer.lower(&hir).expect("lower")
}

/// Every function of `module`, the entry first.
fn functions(module: &FrozenModule) -> impl Iterator<Item = &LirOwned> {
    std::iter::once(&module.entry).chain(&module.closures)
}

/// The static region slots the instructions and terminators of every function
/// in `module` name, read off their debug form, which prints every slot as
/// `StaticRegion(N)`.
fn named_slots(module: &FrozenModule) -> Vec<u32> {
    let mut text = String::new();
    for func in functions(module) {
        for block in func.view().blocks() {
            for instr in block.instrs() {
                text.push_str(&format!("{instr:?}\n"));
            }
            text.push_str(&format!("{:?}\n", block.terminator()));
        }
    }
    let mut slots = Vec::new();
    for piece in text.split("StaticRegion(").skip(1) {
        let digits: String = piece.chars().take_while(char::is_ascii_digit).collect();
        slots.push(digits.parse().expect("a StaticRegion prints its slot"));
    }
    slots
}

/// How many instructions of every function in `module` satisfy `pred`.
fn count_in_module(module: &FrozenModule, pred: impl Fn(&InstrRef<'_>) -> bool) -> usize {
    functions(module).map(|f| func_count(f, &pred)).sum()
}

fn count_decref_regions(module: &FrozenModule) -> usize {
    count_in_module(module, |i| matches!(i, InstrRef::DecrefRegion { .. }))
}

fn count_decref_value_regions(module: &FrozenModule) -> usize {
    count_in_module(module, |i| matches!(i, InstrRef::DecrefValueRegion { .. }))
}

fn count_adopt_regions(module: &FrozenModule) -> usize {
    count_in_module(module, |i| matches!(i, InstrRef::AdoptRegion { .. }))
}

fn count_load_self(module: &FrozenModule) -> usize {
    count_in_module(module, |i| matches!(i, InstrRef::LoadSelf { .. }))
}

/// The canonical captured-non-reassigned-mutable shape
/// (region-capture-cell-noreassign-uaf.lisp): `@acc` is boxed in a
/// `MakeCaptureCell` (captured by closures, never reassigned); its init is an
/// opaque call result released by `LoadLocal(slot) + DecrefValueRegion`
/// (which unwraps the cell); the cell's own region is released by a plain
/// `DecrefRegion` at the same decref_point.
const CAPTURE_CELL_SHAPE: &str = "(begin \
     (def @acc (f 1 2 3)) \
     (def u1 (fn () acc)) (def u2 (fn () acc)) (def u3 (fn () acc)) \
     (def u4 (fn () acc)) (def u5 (fn () acc)) \
     (g (u1)) (g (u5)))";

/// Rewrite every `StaticRegion(N)` in a compact-debug LIR dump to its
/// first-appearance rank. Static region ids come from a process-global
/// counter (`new_static_region`), so absolute ids legitimately differ
/// between two compiles of the same source; the *order in which slots are
/// minted and used* is what must be deterministic.
fn canonicalize_static_regions(s: &str) -> String {
    let mut ranks: HashMap<u64, usize> = HashMap::new();
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    const NEEDLE: &str = "StaticRegion(";
    while let Some(pos) = rest.find(NEEDLE) {
        let num_start = pos + NEEDLE.len();
        out.push_str(&rest[..num_start]);
        rest = &rest[num_start..];
        let num_len = rest.find(')').expect("unclosed StaticRegion(");
        let id: u64 = rest[..num_len]
            .trim()
            .trim_end_matches(',')
            .parse()
            .expect("StaticRegion id");
        let next = ranks.len();
        let rank = *ranks.entry(id).or_insert(next);
        out.push_str(&format!("#{rank}"));
        rest = &rest[num_len..];
    }
    out.push_str(rest);
    out
}

/// Pointers to every `HirKind::Return`'s value child — the node `lower_return`
/// (and so the coalescing predicate) receives. Raw pointers because
/// `for_each_child`'s closure cannot extend the borrow; the HIR outlives the
/// vector at every call site.
fn return_value_ptrs(hir: &Hir) -> Vec<*const Hir> {
    fn go(h: &Hir, out: &mut Vec<*const Hir>) {
        if let HirKind::Return { value } = &h.kind {
            out.push(&**value as *const Hir);
        }
        h.for_each_child(|c| go(c, out));
    }
    let mut out = Vec::new();
    go(hir, &mut out);
    out
}

/// A function's instructions across all blocks, flattened in emission order —
/// for order-sensitive region-RC assertions.
fn flat_instrs(func: &LirOwned) -> Vec<InstrRef<'_>> {
    func.view().nodes().map(|n| n.instr()).collect()
}

fn func_count(func: &LirOwned, pred: impl Fn(&InstrRef<'_>) -> bool) -> usize {
    flat_instrs(func).iter().filter(|i| pred(i)).count()
}

/// True if any of the function's instructions names a static region (an
/// allocation or a per-call routing region — `InstrRef::region`). A function with
/// none allocates nothing, so it has no fresh local region a return could coalesce
/// onto — its tail mint must stay value-resolved.
fn allocates_or_calls(func: &LirOwned) -> bool {
    func.view().nodes().any(|n| n.region().is_some())
}

/// Pin the emission at a coalesced site: under `debug_assertions` the
/// lowerer emits `AssertRegionMatches { region_id }` immediately before the
/// coalesced `IncrefRegion { region_id }`, naming the SAME slot; in release it
/// emits no oracle at all.
fn assert_coalesced_oracle_precedes(func: &LirOwned) {
    let instrs = flat_instrs(func);
    let inc_pos = instrs
        .iter()
        .position(|i| matches!(i, InstrRef::IncrefRegion { .. }))
        .expect("a coalesced IncrefRegion");
    let inc_slot = match instrs[inc_pos] {
        InstrRef::IncrefRegion { region_id } => region_id,
        _ => unreachable!(),
    };
    if cfg!(debug_assertions) {
        match inc_pos.checked_sub(1).map(|p| instrs[p]) {
            Some(InstrRef::AssertRegionMatches { region_id, .. }) => assert_eq!(
                region_id, inc_slot,
                "the oracle must guard the SAME slot the coalesced IncrefRegion uses",
            ),
            other => panic!(
                "debug builds must emit AssertRegionMatches immediately before the \
                 coalesced IncrefRegion; found {other:?}",
            ),
        }
    } else {
        assert!(
            !instrs
                .iter()
                .any(|i| matches!(i, InstrRef::AssertRegionMatches { .. })),
            "release builds must not emit the debug-only AssertRegionMatches",
        );
    }
}

const BUILDER_IDIOM: &str = "(begin (%pair (%pair 1 2) 3) nil)";

/// The static region slots the builder idiom's two `%pair` allocations
/// (`InstrRef::List`) are emitted against, in the entry function. The discarded
/// nested literal is the only source of `List` in the entry (the letrec stub
/// lambdas are `MakeClosure`s; their rest-arg bodies live in closures).
fn builder_pair_slots(module: &FrozenModule) -> Vec<StaticRegion> {
    flat_instrs(&module.entry)
        .into_iter()
        .filter_map(|i| match i {
            InstrRef::List { region, .. } => Some(region),
            _ => None,
        })
        .collect()
}

// ── Themed test submodules ───────────────────────────────────────
mod basics;
mod cells;
mod coalesce;
mod cycletail;
mod heap;
mod keyword;
mod lets;
mod loops;
mod merge;
mod regs;
mod release;
mod restlist;
mod view;
