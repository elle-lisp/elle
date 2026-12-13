// audited: 2026-12-12
//! The transfer function: one node's type, given the environment the ascent has built so far.
//!
//! The binding forms, the branching forms and the call rules are each a
//! submodule. What stays here is the dispatch and the leaves.
//!
//! docs/impl/typeinfer.md
//! docs/impl/typeinfer/facts.md

use super::*;

mod binder;
mod branch;
mod call;

impl Infer<'_> {
    /// Infer the type of a single HIR node.
    pub(super) fn infer(&mut self, hir: &Hir) -> TyId {
        match &hir.kind {
            // Literals
            HirKind::Nil => TypeInterner::NIL,
            HirKind::Bool(_) => TypeInterner::BOOL,
            HirKind::Int(_) => TypeInterner::INT,
            HirKind::Float(_) => TypeInterner::FLOAT,
            HirKind::String(_) => TypeInterner::STRING,
            // A short string literal is the quote of an inline string
            // (`HirKind::string_literal`), and still a string.
            HirKind::Quote(v) if v.is_string() => TypeInterner::STRING,
            HirKind::Keyword(_) => TypeInterner::KEYWORD,
            HirKind::EmptyList => TypeInterner::EMPTY_LIST,

            // Variable reference
            HirKind::Var(binding) => self
                .binding_types
                .get(binding)
                .copied()
                .unwrap_or(TypeInterner::TOP),

            // Intrinsic operations — known return types
            HirKind::Intrinsic { op, args } => {
                for arg in args {
                    let ty = self.infer(arg);
                    self.hir_types.insert(arg.id, ty);
                }
                intrinsic_return_type(*op, args, &self.interner, &self.hir_types)
            }

            // Binding forms — `binder.rs`
            HirKind::Let { bindings, body } | HirKind::Letrec { bindings, body } => {
                self.infer_let(bindings, body)
            }
            HirKind::Assign { target, value }
            | HirKind::Define {
                binding: target,
                value,
            } => self.infer_define(*target, value),
            HirKind::Loop { bindings, body } => self.infer_loop(bindings, body),
            HirKind::MakeCell { value } => self.infer_make_cell(value),
            HirKind::DerefCell { cell } => self.infer_deref_cell(cell),
            HirKind::SetCell { cell, value } => self.infer_set_cell(cell, value),

            // Branching forms — `branch.rs`
            HirKind::If {
                cond,
                then_branch,
                else_branch,
            } => self.infer_if(cond, then_branch, else_branch),
            HirKind::Match { value, arms } => self.infer_match(value, arms),
            HirKind::Cond {
                clauses,
                else_branch,
            } => self.infer_cond(clauses, else_branch.as_deref()),
            HirKind::Begin(exprs) => self.infer_sequence(exprs),
            HirKind::Block { block_id, body, .. } => self.infer_block(*block_id, body),
            HirKind::Break { block_id, value } => self.infer_break(*block_id, value),
            HirKind::And(exprs) | HirKind::Or(exprs) => self.infer_shortcircuit(exprs),

            // Call — `call.rs`. The callee may run a closure that writes a
            // shared binding, so the facts about one end here, unless the
            // callee is a native declared to run no Elle code.
            HirKind::Call { func, args, .. } => {
                let ty = self.infer_call(func, args);
                if !runs_no_elle(func, self.arena) {
                    self.end_shared_facts();
                }
                ty
            }

            // An emit parks the fiber, and the code that runs before it
            // resumes may write a shared binding, as a call's callee may.
            HirKind::Emit { value, .. } => {
                let ty = self.infer(value);
                self.hir_types.insert(value.id, ty);
                self.end_shared_facts();
                TypeInterner::TOP
            }

            // Lambda — infer body type; the lambda value itself is a closure
            HirKind::Lambda(lambda) => {
                // A `(numeric!)` declaration is the programmer's numeric contract
                // for the whole body, which the GPU-eligibility gate holds the
                // lowered code to. So it proves every parameter ⊑ Number for the
                // operand contracts, as a call-site join would. An undeclared
                // parameter is left alone: its absence from the environment reads
                // as Top, and a provable one is seeded at Bottom.
                for p in lambda
                    .params
                    .iter()
                    .filter(|p| self.arena.get(**p).declared_numeric)
                {
                    let old = self
                        .binding_types
                        .get(p)
                        .copied()
                        .unwrap_or(TypeInterner::TOP);
                    let floored = declared_floor(*p, old, self.arena, &self.interner);
                    self.binding_types.insert(*p, floored);
                }
                let captures: Vec<Binding> = lambda.captures.iter().map(|c| c.binding).collect();
                self.infer_lambda_body(&captures, &lambda.body);
                TypeInterner::TOP
            }

            // A pattern write: the pass does not follow the value into the
            // pattern, so every binding it writes is unknown — never the `nil`
            // placeholder a file-level `(def [a b] …)` pre-bound it to.
            HirKind::Destructure { pattern, value, .. } => {
                let ty = self.infer(value);
                self.hir_types.insert(value.id, ty);
                for b in pattern.bindings().bindings {
                    self.binding_types.insert(b, TypeInterner::TOP);
                }
                TypeInterner::TOP
            }

            // Return marks a region boundary and leaves the value as it is, so
            // it takes its value's type. `wrap_tail_returns` wraps a lambda's
            // tail in one, and reading Top here would hide every callee's
            // return type from its callers.
            HirKind::Return { value } => {
                let ty = self.infer(value);
                self.hir_types.insert(value.id, ty);
                ty
            }

            // Quoted compound data has the type its template's outermost node
            // materializes to — a quoted proper list IS a pair chain, which is
            // what proves `(%first '(a b c))`.
            HirKind::QuoteConst(template) => {
                use crate::value::ConstTemplate;
                match template {
                    ConstTemplate::Pair(_, _) => TypeInterner::PAIR,
                    ConstTemplate::Array(_) => TypeInterner::ARRAY,
                    ConstTemplate::ArrayMut(_) => TypeInterner::MUTABLE_ARRAY,
                    ConstTemplate::String(_) => TypeInterner::STRING,
                    ConstTemplate::StringMut(_) => TypeInterner::MUTABLE_STRING,
                    ConstTemplate::EmptyList => TypeInterner::EMPTY_LIST,
                    ConstTemplate::Int(_) => TypeInterner::INT,
                    ConstTemplate::Float(_) => TypeInterner::FLOAT,
                    ConstTemplate::Bool(_) => TypeInterner::BOOL,
                    ConstTemplate::Keyword(_) => TypeInterner::KEYWORD,
                    ConstTemplate::Symbol(_) => TypeInterner::SYMBOL,
                    ConstTemplate::Nil => TypeInterner::NIL,
                    _ => TypeInterner::TOP,
                }
            }

            // Everything else — recurse and return Top
            _ => {
                hir.for_each_child(|child| {
                    let ty = self.infer(child);
                    self.hir_types.insert(child.id, ty);
                });
                TypeInterner::TOP
            }
        }
    }
}
