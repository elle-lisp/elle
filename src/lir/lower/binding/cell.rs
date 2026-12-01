// audited: 2026-11-30
//! The `Destructure` node's entry point, the cell delegations, the compiled cell's mint, and the store each bound name takes.
//!
//! src/lir/lower/overview.md
//! docs/impl/region/cells.md
//!
//! Kept together because they all sit on the functionalize/lowerer
//! double-handling contract for capture cells (see `lower_make_cell`).

use super::*;

impl<'a> Lowerer<'a> {
    /// Lower a Destructure node: evaluate the value, then destructure into bindings.
    /// Returns a nil register (destructuring is a statement, not an expression).
    /// `strict`: if true, missing/wrong-type values signal error; if false, produce nil.
    pub(in crate::lir::lower) fn lower_destructure_expr(
        &mut self,
        pattern: &HirPattern,
        value: &Hir,
        strict: bool,
        _span: &Span,
    ) -> Result<Reg, String> {
        let known = self.proven_array_kind(value);
        let value_reg = self.lower_expr(value)?;
        // One cursor per destructure: its builds and the placeholders the
        // solver recorded against this node count in the same order
        // (docs/impl/region/anchors.md).
        let builds = &mut RestBuilds::new();
        // Only the value itself has a type in hand, so only an array pattern
        // at the top takes it; a nested rest tests its value.
        if matches!(pattern, HirPattern::Array { .. } | HirPattern::Tuple { .. }) {
            self.lower_array_destructure(pattern, value_reg, strict, known, builds)?;
        } else {
            self.lower_destructure(pattern, value_reg, strict, builds)?;
        }
        // Destructure produces nil as its expression value
        self.emit_const(ConstRef::Nil)
    }

    /// Lower MakeCell transparently: lower the inner value.
    ///
    /// **Double-handling contract:** Both functionalize AND the lowerer handle
    /// cells. Functionalize inserts explicit MakeCell/DerefCell/SetCell nodes;
    /// the lowerer's lower_let/lower_letrec/lower_define independently wrap
    /// needs_capture bindings in cells. The transparent delegation here works
    /// because both sides agree on which bindings need cells (via
    /// `needs_capture()`).
    pub(in crate::lir::lower) fn lower_make_cell(&mut self, value: &Hir) -> Result<Reg, String> {
        self.lower_expr(value)
    }

    /// Lower DerefCell transparently: lower the inner cell expression.
    ///
    /// See `lower_make_cell` for the double-handling contract. The lowerer's
    /// `lower_var` already unwraps cells for needs_capture bindings, so
    /// DerefCell's child (a Var) produces the unwrapped value directly.
    pub(in crate::lir::lower) fn lower_deref_cell(&mut self, cell: &Hir) -> Result<Reg, String> {
        self.lower_expr(cell)
    }

    /// Lower SetCell — delegates to lower_assign since the lowerer already
    /// handles cell stores. The cell child must be a Var.
    ///
    /// See `lower_make_cell` for the double-handling contract. The lowerer's
    /// `lower_assign` already stores through cells for needs_capture bindings.
    pub(in crate::lir::lower) fn lower_set_cell(
        &mut self,
        cell: &Hir,
        value: &Hir,
    ) -> Result<Reg, String> {
        if let HirKind::Var(binding) = &cell.kind {
            self.lower_assign(binding, value)
        } else {
            Err("SetCell: cell must be a Var".to_string())
        }
    }

    /// Mint `binding`'s COMPILED capture cell holding NIL into its stack slot
    /// `slot`, in the cell region the solver gave the binding at the current
    /// node (`cell_region_for`). One region PER cell: cells that share one
    /// region slot orphan all but the last minted physical region
    /// (docs/impl/region/model.md).
    ///
    /// The cell holds NIL and the binder stores the init THROUGH it, so every
    /// binder shares one store routine (`store_captured_cell_init`). A cell
    /// minted with the init in it is one instruction shorter, but
    /// `MakeCapture` pops its value and pushes the cell. A release naming the
    /// init's register afterwards finds it untracked, and the emitter releases
    /// whatever sits on top instead. `UpdateCapture` pushes the value back, so
    /// the init drop has an operand.
    pub(in crate::lir::lower) fn emit_compiled_cell(
        &mut self,
        binding: Binding,
        slot: u16,
    ) -> Result<(), String> {
        let region = self.cell_region_for(binding);
        let nil_reg = self.emit_const(ConstRef::Nil)?;
        let cell_reg = self.fresh_reg();
        let bi = self.arena.get(binding);
        let (name, mutated) = (bi.name, bi.is_mutated);
        self.emit_alloc_in(region, |region| InstrRef::MakeCaptureCell {
            region,
            dst: cell_reg,
            value: nil_reg,
            name,
            mutated,
        });
        self.emit_binding_store(slot, cell_reg);
        Ok(())
    }

    /// Store a value into a binding, consuming it from the stack.
    /// Used by lower_destructure.
    pub(super) fn lower_bind_value(
        &mut self,
        binding: Binding,
        value_reg: Reg,
    ) -> Result<Reg, String> {
        // Evict stale constant — this binding is being (re-)assigned
        // (e.g., file-scope destructure reusing an earlier binding).
        self.immutable_values.remove(&binding);
        // Allocate slot if not already done (Begin pre-pass may have done it)
        let slot = if let Some(&existing_slot) = self.binding_to_slot.get(&binding) {
            existing_slot
        } else {
            self.allocate_slot(binding)
        };

        let needs_capture = self.arena.get(binding).needs_capture();

        // A compiled cell sits in the slot already, put there by the `Begin`
        // pre-pass; the value is stored THROUGH it.
        let compiled_cell = self.compiled_cell_bindings.contains(&binding);

        if self.in_lambda && needs_capture && !compiled_cell {
            self.upvalue_bindings.insert(binding);
            self.emit(InstrRef::StoreCapture {
                index: slot,
                src: value_reg,
            });
        } else if self.in_lambda && !compiled_cell {
            self.emit_binding_store(slot, value_reg);
        } else if needs_capture {
            // cell was already created in Begin pre-pass
            let cell_reg = self.fresh_reg();
            self.emit(InstrRef::LoadLocal {
                dst: cell_reg,
                slot,
            });
            self.emit(InstrRef::StoreCaptureCell {
                cell: cell_reg,
                value: value_reg,
            });
        } else {
            self.emit_binding_store(slot, value_reg);
        }
        Ok(value_reg)
    }
}
