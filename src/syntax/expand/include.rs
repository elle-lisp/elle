// audited: 2026-11-30
//! Splice an include's file into the sequence that holds it, and the entry points that expand into a sequence.
//!
//! docs/include.md
//! docs/impl/symbol.md
//! src/syntax/expand/overview.md
//!
//! `Includes` (src/pipeline/compile/include.rs) joins an include's path,
//! checks the chain of files being included, and reads the file. This file
//! stamps the forms read and expands each where the include stood.
//!
//! A tree enters the expansion here alone: from a caller, or from an include.
//! Each entry learns the tree's keyword spellings in one walk before it
//! expands, because a macro argument or a quasiquote template can round-trip a
//! keyword as a bare hash, and the conversion back to syntax needs the
//! spelling. A subtree the walk recurses into was learned with its tree, and
//! a transformer's result is spelled by that conversion.

use super::*;
use crate::pipeline::IncludeName;
use crate::syntax::convert::learn_keywords;

impl Expander {
    /// Expand every macro in `syntax`. A position that holds one form takes
    /// the forms of an include inside a `begin`, which bears the span and the
    /// scopes of `syntax`.
    pub fn expand(
        &mut self,
        syntax: Syntax,
        symbols: &mut SymbolTable,
        vm: &mut VM,
    ) -> Result<Syntax, String> {
        learn_keywords(&syntax, symbols);
        self.expand_learned(syntax, symbols, vm)
    }

    /// [`expand`](Self::expand) over `syntax`, whose keywords are learned
    /// already: a subtree of a tree that entered the expansion, or a
    /// transformer's result.
    pub(super) fn expand_learned(
        &mut self,
        syntax: Syntax,
        symbols: &mut SymbolTable,
        vm: &mut VM,
    ) -> Result<Syntax, String> {
        let mut out = Vec::with_capacity(1);
        self.expand_into(syntax, &mut out, symbols, vm)?;
        if let [one] = out[..] {
            return Ok(one);
        }
        let begin = Syntax::with_scope_slice(
            SyntaxKind::Symbol(self.arena.text("begin")),
            syntax.span,
            syntax.scope_slice(),
        );
        out.insert(0, begin);
        Ok(Syntax::with_scope_slice(
            SyntaxKind::List(self.arena.nodes(&out)),
            syntax.span,
            syntax.scope_slice(),
        ))
    }

    /// Expand a file's top-level `forms` in order, each include among them
    /// spliced where it stands.
    pub(crate) fn expand_forms(
        &mut self,
        forms: Vec<Syntax>,
        symbols: &mut SymbolTable,
        vm: &mut VM,
    ) -> Result<Vec<Syntax>, String> {
        let mut out = Vec::with_capacity(forms.len());
        for form in forms {
            learn_keywords(&form, symbols);
            self.expand_into(form, &mut out, symbols, vm)?;
        }
        Ok(out)
    }

    /// Splice the file `name` names in place of the include `form`. Each form
    /// read takes every scope of the include's head, so it resolves names as
    /// code written at the include does, and expands onto `out`.
    pub(super) fn splice_include(
        &mut self,
        form: Syntax,
        name: IncludeName,
        out: &mut Vec<Syntax>,
        symbols: &mut SymbolTable,
        vm: &mut VM,
    ) -> Result<(), String> {
        let (read, mark) = self
            .includes
            .enter(&self.arena, &form, name, vm.fiber.withheld)?;
        let scopes = form.as_list().map_or(&[][..], |items| items[0].scopes());
        let mut spliced = Ok(());
        for item in read {
            learn_keywords(&item, symbols);
            let item = scopes
                .iter()
                .fold(item, |item, scope| self.add_scope_recursive(item, *scope));
            spliced = self.expand_into(item, out, symbols, vm);
            if spliced.is_err() {
                break;
            }
        }
        self.includes.leave(mark);
        spliced
    }
}
