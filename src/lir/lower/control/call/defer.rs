// audited: 2026-11-29
//! Whether a tail call's callee closure dies at the call, so the new
//! activation must take over the release the frame replacement strands.
//!
//! docs/impl/selfrec.md
//! docs/impl/region/cycletail.md
//! docs/impl/region/relocate.md

use super::*;

impl<'a> Lowerer<'a> {
    /// Does this tail call's callee CLOSURE die at the call node? That is, is it a
    /// per-call local closure whose `DecrefRegion` the solver placed here, which
    /// the frame-replacing `TailCall` then strands as dead code? If so, the new
    /// activation must TAKE OVER that release (run it when it completes) to
    /// supply the missing decref. It is a deferred decref on a still-`Counted`
    /// region, never an ownership-forest adoption.
    ///
    /// Asked in two layers. The **binding-keyed channels** come first. A callee the
    /// enclosing letrec or `def` marked stranded owns a release that this call's
    /// frame replacement leaves in dead code, wherever the binder placed it. So
    /// nothing about this node's own demises can answer for it. Each channel's arm
    /// below carries its own argument.
    ///
    /// Every other callee is decided by three facts:
    /// - **region-locality** (a region fact): the callee's region demises at this
    ///   call's `decref_point` (this node), or the branch-arm window anchored its
    ///   release past a branch this call leaves (`anchored_callee_calls`). AND its
    ///   decref is one the frame owns (not in `suppressed_decref_regions`). A
    ///   program-root callee (a top-level `defn`) or a primitive has no per-call
    ///   region here. The store path owns a suppressed region's decref, which was
    ///   never stamped as an ordinary alloc. Deferring either's release
    ///   decrements an RC the frame never raised: a phantom `DecrefRegion`, or a
    ///   use-after-free. `EscapeInfo` cannot express "has an owned per-call
    ///   region here", so this stays a region fact.
    /// - **escape** (the authoritative analysis): the release is deferred only when
    ///   it does NOT escape its definition (`EscapeInfo::lambda_escapes_definition`
    ///   / `binding_escapes_activation`). An escaping closure outlives the call and
    ///   must not be freed by the new activation. This reads the one escape
    ///   analysis every consumer reads, in place of the region-level
    ///   `suppressed_decref_regions` proxy.
    /// - **the move**: no argument the call moves carries the region (`moved`,
    ///   `regions_moved_by`). The frame holds one reference, and the release the
    ///   call strands is it. A moved argument hands that reference to the new
    ///   activation's parameter (Rule 5), so a deferral would spend it twice.
    ///   `(self self …)` is the shape: a parameter passed as its own callee.
    pub(super) fn tail_callee_defers_release(
        &self,
        func: &Hir,
        moved: &rustc_hash::FxHashSet<crate::hir::region::Region>,
    ) -> bool {
        let Some(call_id) = self.current_hir_id else {
            return false;
        };
        // Resolve the callee through the value-transparent wrappers to the
        // Var/Lambda leaf, mirroring the escape walk (`tail_sources`) and the
        // solver's `Return` arm:
        // - a captured callee (a self-recursive `letrec` closure like `fold`'s
        //   `go`, or any closure captured by a sibling) is read through a
        //   `DerefCell` that `functionalize` wraps around a needs-capture
        //   binding;
        // - a literal-lambda callee (`((fn [] …))`) reaches here as the `Let`
        //   the normalizer bound it under, its body the binding `Var`.
        // Without the resolution neither shape ever matches, and its per-call
        // closure region never defers. Every such tail call then leaks the
        // closure and its template. The `protect` body is that shape: the fiber
        // wrapper's tail call to its literal body closure.
        let mut func = func;
        loop {
            func = match &func.kind {
                HirKind::DerefCell { cell } => cell,
                HirKind::Let { body, .. } | HirKind::Letrec { body, .. } => body,
                HirKind::Begin(exprs) | HirKind::Block { body: exprs, .. } => match exprs.last() {
                    Some(last) => last,
                    None => break,
                },
                _ => break,
            };
        }
        let func_regions: Vec<crate::hir::region::Region> = match &func.kind {
            HirKind::Var(b) => self
                .region_info
                .binding_source_regions
                .get(b)
                .cloned()
                .unwrap_or_default(),
            _ => self
                .region_info
                .alloc_region
                .get(&func.id)
                .into_iter()
                .copied()
                .collect(),
        };
        // The three binding-keyed channels below name a release the enclosing letrec
        // (or `def`) left in the dead block past this call. So they are asked before
        // the demise reading. Its `decrefs_by_decref_point` lookup would otherwise
        // refuse a stranded callee wherever this node is nobody's `decref_point`.
        //
        // A self-recursive local closure (cell-free — its self-reference resolves to
        // the executing closure) is a per-call allocation whose region lives through
        // the whole recursion. Its `DecrefRegion` lands at the binding's last use;
        // when the defining body tail-calls the binding, that use is the
        // frame-replacing `TailCall`, which strands the release as dead code
        // (`stranded_self_bindings`). The binding is referenced across branches and in
        // its own body, so `dies_here` (the demise landing at THIS call node) does not
        // reliably catch it. So a tail call to a stranded self-recursive binding
        // defers its region's release directly: the runtime frees it once at the
        // recursion's normal completion (deduped), reclaimed per call like a top-level
        // recursive `defn`. Gating on `stranded_self_bindings` (a body that TAIL-CALLS
        // the binding), not on self-recursion alone, is what keeps it sound. A body
        // that never replaces the frame runs its release LIVE. Deferring it too would
        // free the region twice, and the executing-closure re-dispatch would then read
        // a recycled page.
        //
        // The channel asks escape NOTHING. The strand loses exactly the frame's own
        // reference, and this decref supplies exactly that one at the recursion's
        // normal completion (docs/impl/selfrec.md).
        if let HirKind::Var(b) = &func.kind {
            if self.stranded_self_bindings.contains(b) {
                // Invariant: a stranded self-recursive binding is CELL-FREE
                // (`!needs_capture()`, docs/impl/selfrec.md). The strand site in
                // `binding/let.rs` gates on it, and the one in `binding/define.rs`
                // refuses every captured binding, which covers it. A sibling-captured
                // (`needs_capture`) member's closure region is released by its forward
                // cell's cascade. Deferring its release here decrefs that region a
                // SECOND time, under the still-live cell. Asserting at the CONSUMER
                // catches any strand path that skips the gate, as a panic at the seam.
                debug_assert!(
                    !self.arena.get(*b).needs_capture(),
                    "stranded self-recursive binding {b:?} is needs_capture: its forward \
                     cell already releases the closure region, so a tail-call deferred release would \
                     double-free it (see docs/impl/selfrec.md)"
                );
                return true;
            }
            // A letrec closure-cycle merge member the enclosing letrec's BODY
            // tail-calls. The merged arena's binding-scope DecrefRegion is dead past
            // this frame-replacing TailCall, so the deferred release supplies it
            // once at the recursion's normal completion. This is the mutual twin of
            // the stranded-self deferral above. It is honoured only through a
            // NON-upvalue reference. In the letrec's own function the binding is a
            // plain stack-slot local, while a nested closure reads it as an upvalue.
            // A nested closure's activation completes before later uses of the
            // arena, so deferring there would free it early.
            //
            // The escape gate is the FIBER frontier alone. The return facet is funded
            // as on the self path above. This deferral also runs at the recursion's
            // normal completion, after the `Return` mint that funds the caller's
            // reference. The merge collapses a returned member's region onto the
            // arena, so that mint raises the arena's own count. The merge
            // admits a returned cycle only where the arena's release runs after that
            // mint (docs/impl/region/letrec.md). A member reaches this
            // marking only through an ADMITTED merge, so the gate never re-argues
            // admission; it is kept whole so both ends of the channel state the same
            // premise.
            if self.stranded_cycle_bindings.contains(b) && !self.upvalue_bindings.contains(b) {
                return !self.escape_info.escapes_fiber(*b);
            }
            // A member of the enclosing letrec whose OWN closure region the solver
            // releases at that letrec's scope end (`stranded_member_bindings`). A
            // sibling captures it, so its uses span the letrec. `dies_here` below
            // reads a demise landing at THIS node, so it never sees this one. The
            // relocation must leave that release where it is, because the call is
            // about to enter the very closure it would free. The exemption assumes
            // the new activation takes the release over, which holds only if this
            // deferral reaches it.
            //
            // The escape gate is the FIBER frontier alone, by the same ordering
            // argument the two channels above make. This deferral is a decref that
            // runs at the callee's normal completion, AFTER the `Return` mint that
            // funds the caller's reference, so the return facet needs no bridge.
            // Only a fiber crossing hands the closure to a holder the compiler did
            // not place. The non-upvalue guard is the cycle channel's: a nested
            // closure that captures the member completes its own activation before
            // the enclosing letrec's later uses, so deferring there frees early.
            if self.stranded_member_bindings.contains(b) && !self.upvalue_bindings.contains(b) {
                return !self.escape_info.escapes_fiber(*b);
            }
        }
        // Any other reference to a closure-cycle merge member never defers. The
        // merge's own channel releases the merged arena exactly once: the
        // binding-scope DecrefRegion, or the stranded-cycle deferral above. A
        // second deferred release would release the still-live arena a second
        // time, a double-free on a non-tail letrec body where the binding-scope
        // drop fires live. The second release could come from an interior sibling
        // rotation (`ev` tail-calling `od`, whose region demises at that in-body
        // call node and would pass `dies_here` below), or from a nested-closure call.
        if func_regions
            .iter()
            .any(|r| self.region_info.closure_cycle_members.contains(r))
        {
            return false;
        }
        // Region-locality, the move, then escape: the three facts the doc
        // comment names. A release the branch-arm window anchored past a branch
        // this call leaves is the call's to defer as well
        // (docs/impl/region/window.md).
        let dying = self.decrefs_by_decref_point.get(&call_id);
        let anchored = self.region_info.anchored_callee_calls.get(&call_id);
        if dying.is_none() && anchored.is_none() {
            return false;
        }
        let dying_here: Vec<_> = func_regions
            .iter()
            .filter(|r| {
                (dying.is_some_and(|d| d.contains(r)) || anchored.is_some_and(|a| a.contains(r)))
                    && !self.region_info.suppressed_decref_regions.contains(r)
            })
            .collect();
        // One dying region a moved argument carries refuses the whole deferral:
        // the runtime defers the closure's region, whichever of these it is, and
        // a refusal can only over-keep.
        let moved_here = dying_here
            .iter()
            .any(|r| moved.contains(&self.region_info.merged_root(**r)));
        let escapes = match &func.kind {
            HirKind::Var(b) => self.escape_info.binding_escapes_activation(*b),
            _ => self.escape_info.lambda_escapes_definition(func.id),
        };
        !dying_here.is_empty() && !moved_here && !escapes
    }
}
