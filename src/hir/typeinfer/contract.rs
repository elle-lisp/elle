// audited: 2026-12-06
//! The intrinsic operand proofs: prove-or-reject, per docs/intrinsics.md.
//!
//! A `%`-intrinsic in call position is a compile-time type-checked request for
//! the fast lowering. Each op carries a soundness contract derived from what
//! its lowering actually trusts: the opcode handlers in `src/vm/`, where wrong
//! operands compute garbage, never a catchable error. Every call-position use
//! must discharge it from the inferred operand types. Proven ⇒ the site lowers
//! and is silent; provably wrong **or unprovable** ⇒ compile error.
//! Value-position uses are the registered `NativeFn`, which validates at
//! runtime — nothing to prove there.
//!
//! Call-position sites appear in two HIR shapes, checked identically: the
//! opcode `Intrinsic` node (non-storing ops) and the native funnel `Call`
//! whose callee is the `%`-named NativeFn (storing/copying ops — the
//! escape-correct region path).
//!
//! The div family (`%div`/`%rem`/`%mod`) carries a **value** obligation on top
//! of the type: the divisor must be provably nonzero (integer division by
//! zero has no silent total semantics). Nonzero facts flow like the type
//! narrowing does: a nonzero literal, a binding initialized from one, or a
//! diverging zero guard (`(when (%eq d 0) (error …))`) upstream of the site.
//! A write, a loop turn, a call or an `emit` that may change the binding ends
//! the fact (docs/impl/typeinfer/facts.md).
//!
//! The concern splits across three submodules: `table` (the declarative
//! contract row per op), `walk` (the evaluation-order traversal carrying
//! nonzero facts), and `check` (discharging one site's row).

use super::*;
use crate::error::LResult;
use rustc_hash::FxHashSet;
use std::collections::HashSet;

mod check;
mod table;
mod walk;

// Sibling submodules reach these declarative/per-site helpers through the
// root's `super::*`; the entry point below reaches `walk`.
use check::check_op;
use table::{op_contract, Contract, ARRAY_FAMILY, STRING_FAMILY, STRUCT_FAMILY};
use walk::walk;

/// Nonzero-divisor flow environment: bindings proven ≠ 0 on the current path.
#[derive(Default, Clone)]
struct NonzeroEnv(HashSet<Binding>);

impl NonzeroEnv {
    fn apply(&mut self, facts: &[guard::Fact]) {
        for f in facts {
            if let guard::Fact::Nonzero(b) = f {
                self.0.insert(*b);
            }
        }
    }
    fn insert(&mut self, b: Binding) -> bool {
        self.0.insert(b)
    }
    fn invalidate(&mut self, b: Binding) {
        self.0.remove(&b);
    }
    fn proves(&self, b: Binding) -> bool {
        self.0.contains(&b)
    }
    /// A call or an `emit` let other code run, which may have written a
    /// shared binding: end every fact about one.
    fn end_shared(&mut self, arena: &BindingArena, captured: &FxHashSet<Binding>) {
        self.0.retain(|b| !is_shared(*b, arena, captured));
    }
    /// After a branching form, hold the facts that hold at the end of every
    /// arm in `paths`, the arms that fall through. When none does, nothing
    /// after the form runs, and the facts stay as they are.
    fn meet(&mut self, paths: Vec<NonzeroEnv>) {
        let mut paths = paths.into_iter();
        let Some(mut met) = paths.next() else {
            return;
        };
        for p in paths {
            met.intersect(&p);
        }
        *self = met;
    }
    /// Keep only the facts `other` holds too.
    fn intersect(&mut self, other: &NonzeroEnv) {
        self.0.retain(|b| other.0.contains(b));
    }
}

/// Does `op`'s lowering trust anything about its operands? An op total on
/// every value has nothing to prove, so a site of it is never rejected.
pub(super) fn has_obligation(op: IntrinsicOp) -> bool {
    !matches!(op_contract(op), Contract::Total)
}

/// Check every call-position `%`-intrinsic in the tree against its contract.
/// Walks in evaluation order, carrying the nonzero-divisor facts.
pub(super) fn check_intrinsic_operand_proofs(
    hir: &Hir,
    hir_types: &NodeTypes,
    arena: &BindingArena,
) -> LResult<()> {
    let interner = TypeInterner::new();
    let mut env = NonzeroEnv::default();
    walk(
        hir,
        hir_types,
        arena,
        &interner,
        &mut env,
        &FxHashSet::default(),
    )
}
