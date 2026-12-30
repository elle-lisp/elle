// audited: 2026-12-30
//! The macro each expanded call named, by the span of the call, so an error can name the form the author wrote.
//!
//! src/syntax/expand/overview.md

use super::Expander;
use crate::syntax::Span;
use std::collections::HashMap;

/// The name of the macro behind each call an expansion rewrote.
#[derive(Default)]
pub(crate) struct MacroCalls {
    names: HashMap<Span, String>,
}

impl MacroCalls {
    /// Note that the call at `call` names the macro `name`. The first call
    /// noted at a span is the one the author wrote: a call its expansion makes
    /// carries the same span, and comes later.
    ///
    /// A datum's forms all stand at the synthetic span, so a name noted there
    /// would answer for each of them.
    pub(super) fn note(&mut self, call: Span, name: &str) {
        if call != Span::synthetic() {
            self.names.entry(call).or_insert_with(|| name.to_string());
        }
    }

    /// The macro whose call stood at `span`, if the form there came from one.
    pub(crate) fn name_at(&self, span: &Span) -> Option<&str> {
        self.names.get(span).map(String::as_str)
    }
}

impl Expander {
    /// Hand over the macro calls of the unit under expansion, and keep none.
    /// Each caller that analyzes what this expander expanded gives them to
    /// its analyzer.
    pub(crate) fn take_macro_calls(&mut self) -> MacroCalls {
        std::mem::take(&mut self.macro_calls)
    }
}
