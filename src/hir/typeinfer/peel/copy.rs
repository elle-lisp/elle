// audited: 2026-12-01
//! A loop body's copy for the peel's first turn: fresh node ids, fresh binders, fresh block ids.
//!
//! docs/impl/typeinfer/peel.md

use crate::hir::arena::BindingArena;
use crate::hir::binding::Binding;
use crate::hir::expr::{BlockId, Hir, HirId, HirKind};
use rustc_hash::FxHashMap;

/// Whether the copy models every form in `h`. A lambda's template and its
/// declared ceiling are keyed by its node, the copy renames no pattern, and a
/// `return` is an exit the write back at the loop's exits does not reach.
pub(super) fn copyable(h: &Hir) -> bool {
    let models = match &h.kind {
        HirKind::Lambda(_) | HirKind::Destructure { .. } | HirKind::Return { .. } => false,
        HirKind::Match { arms, .. } => arms
            .iter()
            .all(|(p, _, _)| p.bindings().bindings.is_empty()),
        HirKind::Error => false,
        _ => true,
    };
    let mut all = models;
    h.for_each_child(|c| all = all && copyable(c));
    all
}

/// A copy of a subtree, and where each of its parts came from.
pub(super) struct Copy {
    pub(super) hir: Hir,
    /// Each node's id, mapped to its copy's.
    pub(super) ids: FxHashMap<HirId, HirId>,
    /// Each binding the subtree introduces, mapped to its copy's.
    pub(super) bindings: FxHashMap<Binding, Binding>,
}

/// Copy `h`, which `copyable` admits. Each binding it introduces is minted
/// again with the same metadata, and each block it holds takes an id from
/// `next_block`. A binding it reads from outside keeps its name.
pub(super) fn copy(h: &Hir, arena: &mut BindingArena, next_block: &mut u32) -> Copy {
    let mut introduced = Vec::new();
    h.introduced_bindings(&mut introduced);
    let bindings: FxHashMap<Binding, Binding> = introduced
        .into_iter()
        .map(|b| (b, arena.alloc_from(arena.get(b).clone())))
        .collect();
    let mut blocks = FxHashMap::default();
    blocks_in(h, &mut |b| {
        blocks.insert(b, BlockId(*next_block));
        *next_block += 1;
    });
    let mut hir = h.clone();
    rename(&mut hir, &bindings, &blocks);
    let mut ids = FxHashMap::default();
    renumber(&mut hir, &mut ids);
    Copy { hir, ids, bindings }
}

/// Every block `h` holds, by id.
pub(super) fn blocks_in(h: &Hir, f: &mut impl FnMut(BlockId)) {
    if let HirKind::Block { block_id, .. } = &h.kind {
        f(*block_id);
    }
    h.for_each_child(|c| blocks_in(c, f));
}

/// Rename each binding and each block `h` names, at its binder and at every
/// read and write. A form `copyable` refuses holds no name this reaches.
pub(super) fn rename(
    h: &mut Hir,
    bindings: &FxHashMap<Binding, Binding>,
    blocks: &FxHashMap<BlockId, BlockId>,
) {
    let to = |b: &mut Binding| {
        if let Some(n) = bindings.get(b) {
            *b = *n;
        }
    };
    match &mut h.kind {
        HirKind::Var(b)
        | HirKind::Assign { target: b, .. }
        | HirKind::Define { binding: b, .. } => to(b),
        HirKind::Let { bindings: bs, .. }
        | HirKind::Letrec { bindings: bs, .. }
        | HirKind::Loop { bindings: bs, .. } => bs.iter_mut().for_each(|(b, _)| to(b)),
        HirKind::Block { block_id, .. } | HirKind::Break { block_id, .. } => {
            if let Some(n) = blocks.get(block_id) {
                *block_id = *n;
            }
        }
        _ => {}
    }
    h.for_each_child_mut(|c| rename(c, bindings, blocks));
}

/// Give every node a fresh id, recording the old id's successor.
fn renumber(h: &mut Hir, ids: &mut FxHashMap<HirId, HirId>) {
    let kind = std::mem::replace(&mut h.kind, HirKind::Nil);
    let rebuilt = Hir::new(kind, h.span, h.signal);
    ids.insert(h.id, rebuilt.id);
    *h = rebuilt;
    h.for_each_child_mut(|c| renumber(c, ids));
}
