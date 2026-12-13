// audited: 2026-12-12
//! The `lower_expr` dispatch: one arm per `HirKind`, then the retains and releases the solver placed at the node.
//!
//! docs/impl/lir.md
//! docs/impl/region/model.md
//! docs/impl/region/compensate.md

use super::*;

mod begin;
mod block;
mod boundary;
mod intrinsic;
mod loops;
mod var;

pub(in crate::lir::lower) use var::{SlotRead, VarRead};

impl<'a> Lowerer<'a> {
    /// Lower one HIR expression to LIR, and return the register that holds its value.
    pub(super) fn lower_expr(&mut self, hir: &Hir) -> Result<Reg, String> {
        let saved_span = self.current_span;
        let saved_hir_id = self.current_hir_id;
        self.current_span = hir.span;
        self.current_hir_id = Some(hir.id);

        // When this node is a branch arm whose sibling arm holds a live-in region's
        // `decref_point`, release that region here, at the head of this arm. The
        // release lands in the arm's basic block, before the arm body and so before
        // any tail call the arm makes.
        self.emit_branch_compensation(hir.id);

        let result = match &hir.kind {
            HirKind::Nil => self.emit_const(ConstRef::Nil),
            HirKind::EmptyList => self.emit_const(ConstRef::EmptyList),
            HirKind::Bool(b) => self.emit_const(ConstRef::Bool(*b)),
            HirKind::Int(n) => self.emit_const(ConstRef::Int(*n)),
            HirKind::Float(f) => self.emit_const(ConstRef::Float(*f)),
            HirKind::String(s) => {
                // A literal that fits is a `Quote` (`HirKind::string_literal`):
                // materialized here it would allocate nothing, and the release
                // of its region would name a region no allocation claimed.
                debug_assert!(
                    Value::inline_string(s).is_none(),
                    "a string literal of {} bytes reached lowering as a String",
                    s.len()
                );
                // A string literal is an ordinary allocation (not a pool load):
                // materialize it fresh into its OWN solver-assigned region. The
                // region is resolved from `current_hir_id` (this String node),
                // which the solver gave a region via `alloc_here`. `emit_alloc`
                // stamps the region (arming its `DecrefRegion` at `decref_point`).
                Ok(self.emit_materialize(&crate::value::ConstTemplate::String(s.clone())))
            }
            HirKind::Keyword(name) => {
                self.emit_const(ConstRef::Keyword(crate::value::keyword::keyword_hash(name)))
            }

            HirKind::Var(binding) => self.lower_var(binding),
            HirKind::Let { bindings, body } => self.lower_let(bindings, body, hir.id),
            HirKind::Letrec { bindings, body } => self.lower_letrec(bindings, body, hir.id),
            HirKind::Lambda(lambda) => self.lower_lambda_expr(lambda),

            HirKind::If {
                cond,
                then_branch,
                else_branch,
            } => self.lower_if(cond, then_branch, else_branch),

            HirKind::Begin(exprs) => self.lower_begin(hir.id, exprs),
            HirKind::Block { block_id, body, .. } => self.lower_block(block_id, body),
            HirKind::Break { block_id, value } => self.lower_break(block_id, value),

            HirKind::Call {
                func,
                args,
                is_tail,
            } => self.lower_call(func, args.as_slice(), *is_tail, hir.signal.bits),

            HirKind::Assign { target, value } => self.lower_assign(target, value),
            HirKind::Define { binding, value } => self.lower_define(*binding, value),
            HirKind::Destructure {
                pattern,
                value,
                strict,
            } => self.lower_destructure_expr(pattern, value, *strict, &hir.span),

            HirKind::While { cond, body } => self.lower_while(cond, body),
            HirKind::Loop { bindings, body } => self.lower_loop(bindings, body),
            HirKind::Recur { args } => self.lower_recur(args),

            HirKind::And(exprs) => self.lower_and(exprs),
            HirKind::Or(exprs) => self.lower_or(exprs),

            HirKind::Emit { signal, value } => self.lower_emit(*signal, value),
            HirKind::Quote(value) => self.emit_value_const(*value),
            HirKind::QuoteConst(template) => {
                // Quoted compound data is an ordinary allocation: materialize a
                // FRESH structure from the template into this literal's OWN
                // solver-assigned region each execution (docs/impl/region/model.md).
                // `emit_alloc` stamps the region (arming its `DecrefRegion` at
                // `decref_point`), exactly like `HirKind::String`.
                Ok(self.emit_materialize(template))
            }
            HirKind::Cond {
                clauses,
                else_branch,
            } => self.lower_cond(clauses, else_branch),

            HirKind::Match { value, arms } => self.lower_match(value, arms),
            HirKind::Eval { expr, env } => self.lower_eval(expr, env),
            HirKind::Parameterize { bindings, body } => self.lower_parameterize(bindings, body),

            HirKind::MakeCell { value } => self.lower_make_cell(value),
            HirKind::DerefCell { cell } => self.lower_deref_cell(cell),
            HirKind::SetCell { cell, value } => self.lower_set_cell(cell, value),

            HirKind::Intrinsic { op, args } => self.lower_intrinsic(*op, args),

            HirKind::Return { value } => self.lower_return(value),

            HirKind::Error => Err(format!(
                "internal: error poison node in lowerer at {}",
                hir.span
            )),
        };

        // Emit the retains for the cross-region references at this node, then
        // the release of every region whose `decref_point` is this node. Each
        // region's last use drives its release, not a scope exit.
        let result = match result {
            Ok(result_reg) => {
                self.emit_increfs_for(hir.id);
                // A caller may defer this node's releases and emit them itself. For
                // example, `lower_let` releases a binding's initializer only after it
                // stores the value into the slot the release reloads. Released
                // earlier, the slot would still hold its stamped `nil`, and the value
                // would leak. A release by value may read the node's value back into
                // a fresh register, which the node then answers.
                let reg = if self.deferred_decref_points.contains(&hir.id) {
                    result_reg
                } else {
                    self.emit_decrefs_for(hir.id, Some(result_reg))
                        .unwrap_or(result_reg)
                };
                // The per-arm releases come after the node's own releases, so each
                // one follows the arm's use of the value.
                self.emit_arm_decrefs(hir.id);
                Ok(reg)
            }
            failed => failed,
        };

        self.current_span = saved_span;
        self.current_hir_id = saved_hir_id;
        result
    }
}
