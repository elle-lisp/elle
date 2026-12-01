// audited: 2026-12-01
//! The peel: a loop whose turns hand back a narrower type than it enters with runs its first turn ahead of itself.
//!
//! docs/impl/typeinfer/peel.md
//! docs/impl/typeinfer/facts.md

use super::fold::{count_reads, decided};
use crate::hir::arena::BindingArena;
use crate::hir::binding::Binding;
use crate::hir::expr::{Hir, HirId, HirKind};
use crate::hir::types::{NodeTypes, TyId, TypeInterner};
use rustc_hash::{FxHashMap, FxHashSet};

mod copy;
mod rewrite;
pub(super) use rewrite::apply;

/// The loops in `hir` whose body gains from a peel. `types` is the map the last
/// round settled on; the retyping each loop's estimate writes into it is undone
/// before this returns.
pub(super) fn plan(hir: &Hir, types: &mut NodeTypes, arena: &BindingArena) -> FxHashSet<HirId> {
    let mut reads = FxHashMap::default();
    count_reads(hir, &mut reads);
    let mut planned = FxHashSet::default();
    each_loop(hir, &mut |l| {
        if gains(l, types, arena, &reads) {
            planned.insert(l.id);
        }
    });
    planned
}

fn each_loop<'h>(h: &'h Hir, f: &mut impl FnMut(&'h Hir)) {
    if matches!(h.kind, HirKind::Loop { .. }) {
        f(h);
    }
    h.for_each_child(|c| each_loop(c, f));
}

/// Whether a turn of the loop `l` ends only at its condition's `else`, or never
/// but at a `break` or a raise.
#[derive(Clone, Copy)]
enum Exit {
    Else,
    Never,
}

/// The parts of a loop the peel can take.
struct Turn<'h> {
    /// Each carried binding, with its initial value.
    bindings: &'h [(Binding, Hir)],
    body: &'h Hir,
    /// The operands of the body's one `recur`, which hand back each carried
    /// binding by name.
    handed_back: &'h [Hir],
    exit: Exit,
}

/// The parts of the loop `l`, when the peel can take it.
fn turn(l: &Hir) -> Option<Turn<'_>> {
    let HirKind::Loop { bindings, body } = &l.kind else {
        return None;
    };
    if bindings.is_empty() || !copy::copyable(body) {
        return None;
    }
    let mut recurs = Vec::new();
    recurs_of(body, &mut recurs);
    let [recur] = recurs[..] else {
        return None;
    };
    let HirKind::Recur { args } = &recur.kind else {
        return None;
    };
    let by_name = args.len() == bindings.len()
        && args
            .iter()
            .zip(bindings)
            .all(|(a, (b, _))| matches!(a.kind, HirKind::Var(v) if v == *b));
    if !by_name {
        return None;
    }
    let exit = if ends_in_recur(body) {
        Exit::Never
    } else if matches!(&body.kind, HirKind::If { then_branch, .. } if ends_in_recur(then_branch)) {
        Exit::Else
    } else {
        return None;
    };
    Some(Turn {
        bindings,
        body,
        handed_back: args,
        exit,
    })
}

/// The `recur`s that name the loop whose body `h` is.
fn recurs_of<'h>(h: &'h Hir, out: &mut Vec<&'h Hir>) {
    match &h.kind {
        HirKind::Recur { .. } => out.push(h),
        HirKind::Loop { .. } | HirKind::Lambda(_) => {}
        _ => h.for_each_child(|c| recurs_of(c, out)),
    }
}

fn ends_in_recur(h: &Hir) -> bool {
    match &h.kind {
        HirKind::Recur { .. } => true,
        HirKind::Begin(xs) => xs.last().is_some_and(ends_in_recur),
        HirKind::Let { body, .. } | HirKind::Letrec { body, .. } => ends_in_recur(body),
        _ => false,
    }
}

/// Whether the loop `l` is one the peel takes, and its body decides more tests
/// once every read of a carried binding meets the type the turn hands back.
fn gains(
    l: &Hir,
    types: &mut NodeTypes,
    arena: &BindingArena,
    reads: &FxHashMap<Binding, u32>,
) -> bool {
    let Some(Turn {
        bindings,
        body,
        handed_back,
        ..
    }) = turn(l)
    else {
        return false;
    };
    let lattice = TypeInterner::new();
    let back: FxHashMap<Binding, TyId> = bindings
        .iter()
        .zip(handed_back)
        .map(|((b, _), a)| (*b, types.get(&a.id).copied().unwrap_or(TypeInterner::TOP)))
        .collect();
    if !back.values().all(|t| lattice.is_immediate(*t)) {
        return false;
    }
    let mut introduced = Vec::new();
    body.introduced_bindings(&mut introduced);
    let mut inside = FxHashMap::default();
    count_reads(body, &mut inside);
    if introduced.iter().any(|b| reads.get(b) > inside.get(b)) {
        return false;
    }

    let before = decided(body, types, arena);
    let mut saved = Vec::new();
    retype(body, &back, types, &lattice, &mut saved);
    let after = decided(body, types, arena);
    for (id, old) in saved.into_iter().rev() {
        match old {
            Some(t) => types.insert(id, t),
            None => types.remove(&id),
        };
    }
    after > before
}

/// Meet each read of a carried binding with the type the turn hands it back
/// with, saving what each entry held.
fn retype(
    h: &Hir,
    back: &FxHashMap<Binding, TyId>,
    types: &mut NodeTypes,
    lattice: &TypeInterner,
    saved: &mut Vec<(HirId, Option<TyId>)>,
) {
    if let HirKind::Var(b) = &h.kind {
        if let Some(t) = back.get(b) {
            let old = types.get(&h.id).copied();
            saved.push((h.id, old));
            types.insert(h.id, lattice.meet(old.unwrap_or(TypeInterner::TOP), *t));
        }
    }
    h.for_each_child(|c| retype(c, back, types, lattice, saved));
}
