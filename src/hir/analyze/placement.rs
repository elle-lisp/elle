// audited: 2026-12-30
//! Where a `def` may stand: directly in a body, or in a `begin` that stands directly in one.
//!
//! docs/bindings.md
//!
//! A body marks each of its forms before it analyzes it, and `analyze_expr`
//! takes the mark, so the mark reaches the form itself and none of its
//! operands. A `begin` passes its own mark on to its forms.

use super::*;
use crate::error::LResult;
use crate::syntax::MacroCalls;

/// Where the form the analyzer is dispatching stands.
#[derive(Default, Clone, Copy)]
pub(super) struct Standing {
    /// Whether the next form `analyze_expr` meets stands directly in a body.
    /// A body sets it before each of its forms, and `analyze_expr` takes it.
    next_in_body: bool,
    /// Whether the form being dispatched stands directly in a body.
    in_body: bool,
    /// The form the one being dispatched stands in, past any `begin`: what a
    /// misplaced `def` names.
    standing_in: Option<Syntax>,
    /// The nearest form around the one being analyzed that is no `begin`.
    enclosing: Option<Syntax>,
}

impl<'a> Analyzer<'a> {
    /// Analyze `item`, a form that stands directly in a body.
    pub(super) fn analyze_in_body(&mut self, item: &Syntax) -> LResult<Hir> {
        self.standing.next_in_body = true;
        self.analyze_expr(item)
    }

    /// Take the mark for `syntax`, the form `analyze_expr` is about to
    /// dispatch. Answers what [`Analyzer::leave_form`] restores.
    pub(super) fn enter_form(&mut self, syntax: &Syntax) -> Standing {
        let outer = self.standing;
        self.standing = Standing {
            next_in_body: false,
            in_body: outer.next_in_body,
            standing_in: outer.enclosing,
            // A `begin` passes a misplaced `def`'s blame to the form around it.
            enclosing: if syntax.is_begin() {
                outer.enclosing
            } else {
                Some(*syntax)
            },
        };
        Standing {
            next_in_body: false,
            ..outer
        }
    }

    /// Restore what [`Analyzer::enter_form`] answered, once the form is done.
    pub(super) fn leave_form(&mut self, outer: Standing) {
        self.standing = outer;
    }

    /// Whether the form being dispatched stands directly in a body.
    pub(super) fn in_body(&self) -> bool {
        self.standing.in_body
    }

    /// Run `analyze` over the value of the `def` form `form`, so a `def` in
    /// the value names `form` as the form it stands in.
    pub(super) fn in_def_value<T>(
        &mut self,
        form: Option<Syntax>,
        analyze: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let outer = std::mem::replace(&mut self.standing.enclosing, form);
        let result = analyze(self);
        self.standing.enclosing = outer;
        result
    }

    /// Take the macro calls of the expansion this analyzer reads, by which
    /// [`Analyzer::misplaced_def`] names a form the author wrote.
    pub(crate) fn set_macro_calls(&mut self, calls: MacroCalls) {
        self.macro_calls = calls;
    }

    /// The error of the `def` or `var` form being dispatched, unless it stands
    /// directly in a body. The error names the form it stands in.
    pub(super) fn misplaced_def(&self, form: &'static str, span: Span) -> Option<LError> {
        if self.standing.in_body {
            return None;
        }
        let place = match &self.standing.standing_in {
            Some(outer) => self.describe_form(outer),
            None => "no body".to_string(),
        };
        Some(span.locate(LError::misplaced_def(form, place)))
    }

    /// `form` as an error names it: by its macro when a macro call built it,
    /// and otherwise by its head or its kind.
    fn describe_form(&self, form: &Syntax) -> String {
        let at = form.span;
        let head = form.as_list().and_then(<[Syntax]>::first);
        let name = self
            .macro_calls
            .name_at(&at)
            .or_else(|| head.and_then(Syntax::as_symbol));
        match (name, head) {
            (Some(name), _) => format!("the ({name} ...) form at {at}"),
            (None, Some(_)) => format!("the call at {at}"),
            (None, None) => format!("the {} at {at}", form.kind_label()),
        }
    }
}
