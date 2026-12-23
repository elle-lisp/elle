// audited: 2026-12-22
//! The `escape` dump kind: an id-normalized snapshot of the escape facts and the region
//! instructions they drive.
//!
//! docs/impl/escape.md
//! docs/test-runner.md
//!
//! The other dump bodies mirror `elle --dump=KIND`'s rendering, whose absolute
//! `@`-HirIds differ across compiles. This body is **id-normalized**, so two
//! compiles of the same source render byte-identically, and it is the input to
//! the escape golden (tests/impl/escape-golden.lisp). Escape (`hir/escape.rs`)
//! is the single authority for whether a value escapes; the region solver,
//! `functionalize`, and the lowerer's tail-call predicates read it rather than
//! recomputing a proxy. The snapshot records that surface — escape's verdict
//! projected to regions (`[return_frontier]`) and the RC instructions it drives
//! (`[region_instrs]`) — so a change to escape or its consumers shows as a
//! snapshot diff to review. The emitted RC may *tighten* as escape gains
//! precision; it must never coarsen or introduce a UAF or a leak.
//!
//! ## Sections (the escape producer/consumer surface)
//!
//! - `[needs_capture]` — per program binding: the cell-layout decision
//!   `needs_capture()` (consumed by `functionalize` and the lowerer) and its
//!   independent structural inputs (`mutated`/`immutable`/scope). The
//!   lexical-capture flag `is_captured` is private to the binding arena, with no
//!   escape authority, so it is not rendered.
//! - `[lambda_captures]` — per lambda: its params and capture set (`CaptureInfo`).
//! - `[return_frontier]` — the regions escape's authoritative return verdict
//!   projects onto (`crate::hir::EscapeInfo`, projected through `alloc_region` /
//!   `binding_source_regions` by `region::infer::escape`).
//! - `[suppressed_decref_regions]` — the reassign-gate / store-path-owned set.
//! - `[region_instrs]` — per LIR function, the emitted RC instructions
//!   (`Incref/DecrefRegion`, `Incref/DecrefValueRegion`, `DecrefCellRegion`) and
//!   each tail call's `defer_callee_release` flag — the behavior the facts above produce.
//!
//! ## Normalization (why it is freezable)
//!
//! - **`HirId`** (process-global counter) → `#n` by pre-order `for_each_child`
//!   walk.
//! - **`StaticRegion`** (global `NEXT_STATIC_REGION`) → `s<k>` by first
//!   appearance in the emitted stream.
//! - **`Region`** (per-compilation) → `r<k>` by first appearance over the walk's
//!   allocation sites, then remaining fact-set regions in raw-id order.
//! - **`Binding`** → `b<n>` by dense first-appearance over the program's own HIR
//!   bindings, *not* the raw arena index (the arena also holds compile-time-env
//!   stdlib bindings whose count shifts every program's indices when the prelude
//!   grows). Unreferenced stdlib names and primitives are dropped.
//! - Register operands stay raw (`v<n>`): `Reg` is a counter that restarts in
//!   every function, already run-stable.
//!
//! The region info handed in is computed with the real `PrimitiveClassification`
//! (see `render_all`) — not the bare `analyze_regions` — so the facts match what
//! the lowerer consumed.

use std::collections::HashMap;
use std::fmt::Write;

use crate::hir::region::{Region, RegionInfo, StaticRegion};
use crate::hir::{Binding, BindingArena, CaptureKind, EscapeInfo, Hir, HirId, HirKind};
use crate::lir::{FrozenModule, InstrRef, LirView};

/// Render the normalized escape snapshot for a compiled module.
pub fn escape_module(
    hir: &Hir,
    arena: &BindingArena,
    escape: &EscapeInfo,
    ri: &RegionInfo,
    module: &FrozenModule,
    symbols: Option<&crate::symbol::SymbolTable>,
) -> String {
    // The return frontier — escape's authoritative return verdict projected onto
    // regions. A flat region set; its members feed both the region normalization
    // and the `[return_frontier]` section below.
    let return_frontier =
        crate::hir::return_frontier_regions(escape, &ri.alloc_region, &ri.binding_source_regions);
    // One deterministic pre-order walk yields both id-spaces (the module doc's
    // Normalization list). Primitives are skipped: they are never captured or
    // mutated.
    let mut preorder: Vec<HirId> = Vec::new();
    let mut binding_order: Vec<Binding> = Vec::new();
    let mut seen: std::collections::HashSet<Binding> = std::collections::HashSet::new();
    collect_norm(hir, arena, &mut preorder, &mut binding_order, &mut seen);
    let hir_norm: HashMap<HirId, usize> = preorder
        .iter()
        .enumerate()
        .map(|(i, id)| (*id, i))
        .collect();
    let binding_norm: HashMap<Binding, usize> = binding_order
        .iter()
        .enumerate()
        .map(|(i, b)| (*b, i))
        .collect();
    // Per-binding display name, with the gensym count and unit normalized away
    // (`build_name_labels`). Hygiene rides on scopes, not on the name, so this
    // is display-only.
    let name_label = build_name_labels(&binding_order, arena, symbols);
    let h = |id: HirId| -> String {
        match hir_norm.get(&id) {
            Some(n) => format!("#{n}"),
            None => format!("#?{}", id.0),
        }
    };

    // Region → r<k>: alloc sites in walk order first, then remaining fact-set
    // regions in raw-id order, so the numbering never depends on map iteration.
    let mut region_norm: HashMap<Region, usize> = HashMap::new();
    let mut next_r = 0usize;
    let see_region = |r: Region, m: &mut HashMap<Region, usize>, n: &mut usize| {
        m.entry(r).or_insert_with(|| {
            let k = *n;
            *n += 1;
            k
        });
    };
    for id in &preorder {
        if let Some(r) = ri.alloc_region.get(id) {
            see_region(*r, &mut region_norm, &mut next_r);
        }
    }
    let mut leftover: Vec<Region> = Vec::new();
    leftover.extend(return_frontier.iter().copied());
    leftover.extend(ri.suppressed_decref_regions.iter().copied());
    leftover.sort_by_key(|r| r.0);
    for r in leftover {
        see_region(r, &mut region_norm, &mut next_r);
    }
    let rr = |r: Region| -> String {
        match region_norm.get(&r) {
            Some(k) => format!("r{k}"),
            None => format!("r?{}", r.0),
        }
    };

    let mut s = String::new();

    // [needs_capture] — the program's own bindings, in first-appearance order.
    let _ = writeln!(s, "[needs_capture]");
    for b in &binding_order {
        let bi = arena.get(*b);
        let scope = match bi.scope {
            crate::hir::BindingScope::Parameter => "param",
            crate::hir::BindingScope::Local => "local",
        };
        let _ = writeln!(
            s,
            "  {} {} mutated={} immutable={} needs_capture={}",
            blabel(*b, &binding_norm, &name_label),
            scope,
            bi.is_mutated,
            bi.is_immutable,
            bi.needs_capture(),
        );
    }

    // [lambda_captures] — per lambda, in walk order.
    let _ = writeln!(s, "[lambda_captures]");
    let mut lambdas: Vec<LamInfo> = Vec::new();
    collect_lambdas(hir, &mut lambdas);
    for lam in &lambdas {
        let mut ps: Vec<String> = lam
            .params
            .iter()
            .map(|b| blabel(*b, &binding_norm, &name_label))
            .collect();
        if let Some(rp) = lam.rest {
            ps.push(format!("&rest {}", blabel(rp, &binding_norm, &name_label)));
        }
        let caps: Vec<String> = lam
            .caps
            .iter()
            .map(|(b, k)| {
                // Render the kind WITHOUT the raw `Binding` a `Recursive` variant carries:
                // that index is non-normalized and would make the golden non-deterministic
                // (it is the same binding `blabel` already prints). `Local`/`Capture` keep
                // their `{:?}` form.
                let kstr = match k {
                    CaptureKind::Recursive { .. } => "Recursive".to_string(),
                    other => format!("{other:?}"),
                };
                format!("{}<{}>", blabel(*b, &binding_norm, &name_label), kstr)
            })
            .collect();
        let _ = writeln!(
            s,
            "  {} params=[{}] captures=[{}]",
            h(lam.id),
            ps.join(", "),
            caps.join(", "),
        );
    }

    // [return_frontier] — the regions escape's authoritative return verdict
    // projects onto (a flat set sourced from `crate::hir::EscapeInfo`, not a
    // solver-local fact).
    let _ = writeln!(s, "[return_frontier]");
    let mut rf: Vec<String> = return_frontier.iter().map(|r| rr(*r)).collect();
    rf.sort();
    let _ = writeln!(s, "  [{}]", rf.join(", "));

    // [suppressed_decref_regions] — sorted by normalized region id.
    let _ = writeln!(s, "[suppressed_decref_regions]");
    let mut sup: Vec<String> = ri
        .suppressed_decref_regions
        .iter()
        .map(|r| rr(*r))
        .collect();
    sup.sort();
    let _ = writeln!(s, "  [{}]", sup.join(", "));

    // [region_instrs] — per function, the emitted RC ops + tail deferred-release flags.
    let _ = writeln!(s, "[region_instrs]");
    let mut lir_region_norm: HashMap<StaticRegion, usize> = HashMap::new();
    let mut next_s = 0usize;
    render_func_region_instrs(
        &mut s,
        "entry",
        &module.entry.view(),
        &mut lir_region_norm,
        &mut next_s,
    );
    for (i, f) in module.closures.iter().enumerate() {
        render_func_region_instrs(
            &mut s,
            &format!("closure[{i}]"),
            &f.view(),
            &mut lir_region_norm,
            &mut next_s,
        );
    }

    s
}

/// Append one function's region-relevant instruction stream. Non-RC instructions
/// are elided; block labels are kept so a moved RC op is visible.
fn render_func_region_instrs(
    s: &mut String,
    tag: &str,
    f: &LirView<'_>,
    sn: &mut HashMap<StaticRegion, usize>,
    next_s: &mut usize,
) {
    let name = f.name().unwrap_or("<anon>");
    let _ = writeln!(s, "  ; {tag} {name}");
    let sreg = |r: StaticRegion, m: &mut HashMap<StaticRegion, usize>, n: &mut usize| -> String {
        let k = *m.entry(r).or_insert_with(|| {
            let k = *n;
            *n += 1;
            k
        });
        format!("s{k}")
    };
    for block in f.blocks() {
        for instr in block.instrs() {
            let line = match instr {
                InstrRef::IncrefRegion { region_id } => {
                    format!("IncrefRegion {}", sreg(region_id, sn, next_s))
                }
                InstrRef::DecrefRegion { region_id } => {
                    format!("DecrefRegion {}", sreg(region_id, sn, next_s))
                }
                InstrRef::IncrefValueRegion { src } => format!("IncrefValueRegion v{}", src.0),
                InstrRef::DecrefValueRegion { src } => format!("DecrefValueRegion v{}", src.0),
                InstrRef::DecrefCellRegion { src } => format!("DecrefCellRegion v{}", src.0),
                InstrRef::TailCall {
                    defer_callee_release,
                    ..
                } => {
                    format!("TailCall defer_callee_release={defer_callee_release}")
                }
                InstrRef::TailCallArrayMut {
                    defer_callee_release,
                    ..
                } => {
                    format!("TailCallArrayMut defer_callee_release={defer_callee_release}")
                }
                _ => continue,
            };
            let _ = writeln!(s, "    {}: {}", block.label(), line);
        }
    }
}

fn blabel(
    b: Binding,
    bnorm: &HashMap<Binding, usize>,
    name_label: &HashMap<Binding, String>,
) -> String {
    let name = name_label.get(&b).map(String::as_str).unwrap_or("?");
    match bnorm.get(&b) {
        Some(n) => format!("b{n}({name})"),
        None => format!("b?{}({name})", b.0),
    }
}

/// Build each binding's normalized display name. A gensym name ends in a count:
/// the unit's count and the unit's tag while an expansion runs (`G0-1f2e3d4c`),
/// the process's count at run time (`G26`). Strip the count, and the tag with
/// it, and renumber per base by first appearance over `order` (the deterministic
/// walk). Then the label depends neither on the unit's text nor on how many
/// gensyms the process minted before this compile. Names with no trailing digit
/// run are kept verbatim (`x`, `down`, the synthetic `~`).
fn build_name_labels(
    order: &[Binding],
    arena: &BindingArena,
    symbols: Option<&crate::symbol::SymbolTable>,
) -> HashMap<Binding, String> {
    let mut out: HashMap<Binding, String> = HashMap::new();
    let mut by_raw: HashMap<String, String> = HashMap::new();
    let mut base_ctr: HashMap<String, usize> = HashMap::new();
    for &b in order {
        let raw = symbols
            .and_then(|s| s.name(arena.get(b).name))
            .unwrap_or("~")
            .to_string();
        let label = by_raw.entry(raw.clone()).or_insert_with(|| {
            let counted = without_unit_tag(&raw);
            let base = counted.trim_end_matches(|c: char| c.is_ascii_digit());
            if base.len() == counted.len() || base.is_empty() {
                // no trailing digits (or all-digits, which a symbol never is)
                raw.clone()
            } else {
                let idx = base_ctr.entry(base.to_string()).or_insert(0);
                let label = format!("{base}#{idx}");
                *idx += 1;
                label
            }
        });
        out.insert(b, label.clone());
    }
    out
}

/// `name` without the `-` and eight hex digits an expansion-time gensym
/// appends after its count, or `name` itself when it ends in no such tag.
fn without_unit_tag(name: &str) -> &str {
    let bytes = name.as_bytes();
    let Some(at) = bytes.len().checked_sub(9) else {
        return name;
    };
    let (head, tag) = bytes.split_at(at);
    let hex = |b: &u8| b.is_ascii_digit() || (b'a'..=b'f').contains(b);
    if tag[0] == b'-' && tag[1..].iter().all(hex) && head.last().is_some_and(u8::is_ascii_digit) {
        // The tag is ASCII, so `at` falls between two characters.
        &name[..at]
    } else {
        name
    }
}

/// One pre-order walk collecting both the `HirId` order (the structural
/// traversal — `for_each_child`'s execution order, the natural anchor for the
/// facts) and the first-appearance order of the program's own (non-primitive)
/// bindings. A binding is "noted" at the node that introduces or references it —
/// definitions (Let/Letrec/Loop targets, Lambda params/rest/captures,
/// Assign/Define targets) and plain reads (Var). Pattern bindings
/// (Match/Destructure) are caught when read as a `Var`; one never read is dead
/// and dropped, which is correct.
fn collect_norm(
    hir: &Hir,
    arena: &BindingArena,
    pre: &mut Vec<HirId>,
    order: &mut Vec<Binding>,
    seen: &mut std::collections::HashSet<Binding>,
) {
    pre.push(hir.id);
    let note =
        |b: Binding, order: &mut Vec<Binding>, seen: &mut std::collections::HashSet<Binding>| {
            if !arena.get(b).is_primitive && seen.insert(b) {
                order.push(b);
            }
        };
    match &hir.kind {
        HirKind::Var(b) => note(*b, order, seen),
        HirKind::Let { bindings, .. }
        | HirKind::Letrec { bindings, .. }
        | HirKind::Loop { bindings, .. } => {
            for (b, _) in bindings {
                note(*b, order, seen);
            }
        }
        HirKind::Lambda(lambda) => {
            for p in &lambda.params {
                note(*p, order, seen);
            }
            if let Some(rp) = lambda.rest_param {
                note(rp, order, seen);
            }
            for c in &lambda.captures {
                note(c.binding, order, seen);
            }
        }
        HirKind::Assign { target, .. } => note(*target, order, seen),
        HirKind::Define { binding, .. } => note(*binding, order, seen),
        _ => {}
    }
    hir.for_each_child(|c| collect_norm(c, arena, pre, order, seen));
}

/// Owned per-lambda facts — `for_each_child` hands out short-lived `&Hir`, so we
/// extract what the snapshot needs rather than retaining borrows of the tree.
struct LamInfo {
    id: HirId,
    params: Vec<Binding>,
    rest: Option<Binding>,
    caps: Vec<(Binding, CaptureKind)>,
}

fn collect_lambdas(hir: &Hir, out: &mut Vec<LamInfo>) {
    if let Some(lambda) = hir.kind.as_lambda() {
        out.push(LamInfo {
            id: hir.id,
            params: lambda.params.clone(),
            rest: lambda.rest_param,
            caps: lambda
                .captures
                .iter()
                .map(|c| (c.binding, c.kind))
                .collect(),
        });
    }
    hir.for_each_child(|c| collect_lambdas(c, out));
}
