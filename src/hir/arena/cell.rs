// audited: 2026-12-01
//! Whether a binding needs a cell, which of the two cells it takes, and whether the cell's content is stored again.
//!
//! docs/impl/region/cells.md
//! docs/impl/region/bindings.md
//! docs/impl/region/letrec.md

use super::{BindingInner, BindingScope};

impl BindingInner {
    /// A binding needs a cell if captured (for locals) or mutated (for params).
    ///
    /// Immutable locals skip cell wrapping — they are captured by value.
    /// Exception: pre-bound immutable locals still need cells because they
    /// may be captured before their initializer runs (self-recursion,
    /// forward references).
    pub fn needs_capture(&self) -> bool {
        match self.scope {
            BindingScope::Local => self.is_captured && (!self.is_immutable || self.is_prebound),
            BindingScope::Parameter => self.is_mutated,
        }
    }

    /// A capture cell whose content is RE-STORED over the binding's life — a
    /// `@`-mutable captured local or a mutated captured parameter. A strict subset
    /// of [`needs_capture`](Self::needs_capture): it EXCLUDES the prebound *immutable*
    /// letrec cell (content set once, not re-stored).
    ///
    /// This is the RE-STORE predicate: a read out of such a cell needs a
    /// counted reference because the next re-store (`capture_store_with_rebind`)
    /// decrefs the displaced prior (`RegionInfo::counted_cell_read_sites`,
    /// src/hir/region/info.rs). It is NOT the forest's "capture is a borrow"
    /// predicate. That is the broader [`needs_capture`](Self::needs_capture), which
    /// folds in the prebound letrec cell too. A capture of ANY cell-materialized
    /// binding is a borrow through a separately-owned env cell, never a containment
    /// the closure owns (`region::infer::ownership::capture::capture_containment_edges`).
    /// The letrec cell is not re-stored, so it needs no counted read. It IS a cell
    /// borrow, so its capture yields no containment edge: the two concerns split here.
    pub fn is_restorable_capture_cell(&self) -> bool {
        match self.scope {
            BindingScope::Local => self.is_captured && !self.is_immutable,
            BindingScope::Parameter => self.is_mutated,
        }
    }

    /// A **1-slot container**: a binding whose holder is re-pointed during its
    /// life, so it releases what it held at every re-store
    /// (docs/impl/region/bindings.md).
    ///
    /// This is the same fact as [`is_restorable_capture_cell`](Self::is_restorable_capture_cell)
    /// with the realization dropped from the question. A captured binding
    /// re-stores through the cell's update opcode, which decrefs the displaced
    /// prior. An `@`-mutable local or a loop parameter no closure captures
    /// re-stores through a plain slot store, whose displaced prior the compiler
    /// drops at the same point. Both release the reference a read out of the
    /// binding borrowed, so both oblige the reader to take a counted one
    /// (`RegionInfo::counted_cell_read_sites`). Splitting the obligation by
    /// realization would leave the uncelled half relying on a producer reference
    /// the container may itself have been donated.
    pub fn is_one_slot_container(&self) -> bool {
        self.is_restorable_capture_cell() || self.is_mutated
    }

    /// Mark this binding as one a loop binds, inside the function that holds
    /// it. The analyzer's sole writer (`analyze::scopes::push_entry`), which
    /// asks whether a loop's scope stands between the binding and the nearest
    /// function boundary.
    pub(in crate::hir) fn mark_loop_bound(&mut self) {
        self.is_loop_bound = true;
    }

    /// Does a loop bind this binding inside the function that holds it, so
    /// that each pass binds it anew?
    pub fn is_loop_bound(&self) -> bool {
        self.is_loop_bound
    }

    /// Does this binding's cell lower as a COMPILED `MakeCaptureCell` held in
    /// the binding's own (stack) slot? True outside a lambda for every captured
    /// binding (the pre-pass cell every sibling captures). Inside a lambda body
    /// it is true for two kinds:
    ///
    /// - a captured binding a loop binds. Its binder runs on each pass, and
    ///   each pass's closures need a cell of their own, while `populate_env`
    ///   mints an env cell once per activation;
    /// - the recursive-closure shape (immutable, never mutated,
    ///   lambda-initialized), so the cell is a static-slot allocation the
    ///   closure-cycle merge can collapse with its SCC.
    ///
    /// Any other in-lambda captured binding keeps the runtime `populate_env`
    /// env-cell route (`StoreCapture`).
    ///
    /// The question is the binding's, not the binder form's. `lower_let`,
    /// `lower_letrec`, `lower_begin`'s pre-pass, and the region walk's matching
    /// arms all read this one predicate. The walk must mirror the lowerer's
    /// `MakeCaptureCell` sites exactly, or a cell region is a phantom (no
    /// allocation) or missing (an allocation with no region).
    pub fn compiled_forward_cell(&self, init_is_lambda: bool, in_lambda: bool) -> bool {
        self.needs_capture()
            && (!in_lambda
                || self.is_loop_bound
                || (init_is_lambda && self.is_immutable && !self.is_mutated))
    }
}
