// audited: 2026-12-01
//! The peel's rewrite: a loop becomes its first turn's copy, whose `recur` is the loop, and every exit writes back.
//!
//! docs/impl/typeinfer/peel.md

use super::copy;
use super::{turn, Exit, Turn};
use crate::hir::arena::BindingArena;
use crate::hir::binding::Binding;
use crate::hir::expr::{BlockId, Hir, HirId, HirKind};
use crate::hir::typeinfer::graft::{GraftRecord, Readings};
use crate::syntax::Span;
use rustc_hash::{FxHashMap, FxHashSet};

/// Peel each planned loop, innermost first, so an outer loop's first turn
/// copies an inner loop already peeled. The record and its readings follow
/// each copy.
pub(in crate::hir::typeinfer) fn apply(
    hir: &mut Hir,
    planned: &FxHashSet<HirId>,
    arena: &mut BindingArena,
    record: &mut GraftRecord,
    readings: &mut Readings,
) {
    let mut next_block = 0;
    copy::blocks_in(hir, &mut |b| next_block = next_block.max(b.0 + 1));
    let mut peeler = Peeler {
        planned,
        arena,
        record,
        readings,
        next_block,
    };
    peeler.walk(hir);
}

struct Peeler<'a> {
    planned: &'a FxHashSet<HirId>,
    arena: &'a mut BindingArena,
    record: &'a mut GraftRecord,
    readings: &'a mut Readings,
    next_block: u32,
}

impl Peeler<'_> {
    fn walk(&mut self, h: &mut Hir) {
        h.for_each_child_mut(|c| self.walk(c));
        if self.planned.contains(&h.id) {
            self.peel(h);
        }
    }

    /// `(loop [p e] body)` becomes `(let [p e] first)`, where `first` is a copy
    /// of the body whose `recur` is the loop. The loop carries each `p` as a
    /// fresh `q` that starts from the first turn's `p`, and writes `q` back to
    /// `p` at every exit, so code after the loop reads `p` as before.
    fn peel(&mut self, h: &mut Hir) {
        let Some(Turn { exit, .. }) = turn(h) else {
            return;
        };
        let (span, signal) = (h.span, h.signal);
        let HirKind::Loop { bindings, mut body } = std::mem::replace(&mut h.kind, HirKind::Nil)
        else {
            unreachable!("turn matched a loop");
        };

        let mut first = copy::copy(&body, self.arena, &mut self.next_block);
        let copied = self.record.follow_copy(&first.ids, &first.bindings);
        self.readings.follow(&copied);

        let carried: FxHashMap<Binding, Binding> = bindings
            .iter()
            .map(|(p, _)| (*p, self.arena.alloc_from(self.arena.get(*p).clone())))
            .collect();
        let write_back = |span| -> Vec<Hir> {
            bindings
                .iter()
                .map(|(p, _)| {
                    let q = Hir::silent(HirKind::Var(carried[p]), span);
                    Hir::silent(
                        HirKind::Assign {
                            target: *p,
                            value: Box::new(q),
                        },
                        span,
                    )
                })
                .collect()
        };
        let mut inner = FxHashSet::default();
        copy::blocks_in(&body, &mut |b| {
            inner.insert(b);
        });
        copy::rename(&mut body, &carried, &FxHashMap::default());
        write_back_at_breaks(&mut body, &inner, &write_back);
        if let (Exit::Else, HirKind::If { else_branch, .. }) = (exit, &mut body.kind) {
            prepend(else_branch, write_back(span));
        }

        let mut steady = Some((carried, body));
        replace_recur(&mut first.hir, &mut |recur_args| {
            let (carried, body) = steady.take().expect("the first turn holds one recur");
            let inits = bindings.iter().map(|(p, _)| carried[p]).zip(recur_args);
            let kind = HirKind::Loop {
                bindings: inits.collect(),
                body,
            };
            Hir::new(kind, span, signal)
        });
        *h = Hir::new(
            HirKind::Let {
                bindings,
                body: Box::new(first.hir),
            },
            span,
            signal,
        );
    }
}

/// Write each carried value back before every `break` that leaves the loop.
fn write_back_at_breaks(
    h: &mut Hir,
    inner: &FxHashSet<BlockId>,
    write_back: &impl Fn(Span) -> Vec<Hir>,
) {
    match &h.kind {
        HirKind::Break { block_id, .. } if !inner.contains(block_id) => {
            let span = h.span;
            prepend(h, write_back(span));
        }
        HirKind::Lambda(_) => {}
        _ => h.for_each_child_mut(|c| write_back_at_breaks(c, inner, write_back)),
    }
}

/// `h` becomes `(begin writes… h)`.
fn prepend(h: &mut Hir, mut writes: Vec<Hir>) {
    let (span, signal) = (h.span, h.signal);
    let last = std::mem::replace(h, Hir::silent(HirKind::Nil, span));
    writes.push(last);
    *h = Hir::new(HirKind::Begin(writes), span, signal);
}

/// Replace the loop's own `recur` in `h` with what `with` builds from its
/// operands.
fn replace_recur(h: &mut Hir, with: &mut impl FnMut(Vec<Hir>) -> Hir) {
    match &mut h.kind {
        HirKind::Recur { args } => {
            let args = std::mem::take(args);
            *h = with(args);
        }
        HirKind::Loop { .. } | HirKind::Lambda(_) => {}
        _ => h.for_each_child_mut(|c| replace_recur(c, with)),
    }
}
