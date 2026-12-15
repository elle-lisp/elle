// audited: 2026-12-14
//! The compile-time refusal of a call whose callee the analyzer knows is of a kind no call accepts.
//!
//! docs/functions.md
//! src/hir/analyze/overview.md

use super::*;
use crate::error::LResult;

/// The value of each immutable binding whose initializer is a constant, and
/// each call through a binding whose initializer the pass has not finished.
#[derive(Default)]
pub(in crate::hir::analyze) struct Constants {
    values: HashMap<Binding, Value>,
    pending: Vec<(Binding, Span)>,
}

impl<'a> Analyzer<'a> {
    /// Record `value` as the compile-time value of `binding`, when the binding
    /// is immutable and `constant_value` answers for `value`.
    pub(in crate::hir::analyze) fn record_constant(&mut self, binding: Binding, value: &Hir) {
        if !self.arena.get(binding).is_immutable {
            return;
        }
        let values = &self.constants.values;
        if let Some(constant) = crate::hir::constant_value(value, |b| values.get(b).copied()) {
            self.constants.values.insert(binding, constant);
        }
    }

    /// Refuse a call on `func` when its value is of a kind no call accepts
    /// (`never_callable`). A binding whose initializer is still pending may
    /// take its value later in the pass, from a later `letrec` initializer, so
    /// its call waits for `report_refused_calls`.
    pub(super) fn check_callee(&mut self, func: &Hir, span: Span) -> LResult<()> {
        if let HirKind::Var(binding) = &func.kind {
            if self.arena.get(*binding).init_pending {
                self.constants.pending.push((*binding, span));
                return Ok(());
            }
        }
        let values = &self.constants.values;
        match crate::hir::constant_value(func, |b| values.get(b).copied()) {
            Some(value) if never_callable(value) => Err(self.not_callable(value, span)),
            _ => Ok(()),
        }
    }

    /// Report the first call that waited for its binding's initializer, when
    /// the binding's value is of a kind no call accepts.
    pub(in crate::hir::analyze) fn report_refused_calls(&mut self) -> LResult<()> {
        let pending = std::mem::take(&mut self.constants.pending);
        let refused = pending.into_iter().find_map(|(binding, span)| {
            let value = *self.constants.values.get(&binding)?;
            never_callable(value).then_some((value, span))
        });
        match refused {
            Some((value, span)) => Err(self.not_callable(value, span)),
            None => Ok(()),
        }
    }

    /// The error for a call on `value`, spelled with this instance's names.
    fn not_callable(&self, value: Value, span: Span) -> crate::error::LError {
        let value = value.display_with(Some(&*self.symbols));
        span.compile_err(format!("{} is not callable", value))
    }
}

/// Whether no call accepts `value`, by its kind alone. The test reads the
/// kind, never the heap bit: a short string has no heap bit, and a call on
/// it reads a grapheme.
fn never_callable(value: Value) -> bool {
    value.is_nil()
        || value.is_empty_list()
        || value.is_bool()
        || value.is_number()
        || value.is_keyword()
        || value.is_symbol()
}
