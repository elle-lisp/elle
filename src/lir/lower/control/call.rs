// audited: 2026-12-20
//! Lowering a call: the argument loop that decides what each argument owes, and the dispatch to the tail, spliced and ordinary arms.
//!
//! docs/impl/region/rules.md

use super::*;

mod defer;
mod handoff;
mod splice;
mod tail;

use handoff::{BorrowedArgs, Offer, OfferBuf};

/// Does this HIR subtree lower a **loop** (a back-edge) in the CURRENT function —
/// a `While`/`Loop` not inside a nested lambda?
///
/// The bytecode VM is stack-based: a call parks each already-lowered argument on
/// the operand stack while it lowers the next. A loop, on re-entering its head,
/// resets the operand stack to its head-block layout. That layout does not
/// include an earlier argument value parked *below* the loop's working set. So
/// the value is dropped, and the call reads whatever sits in its slot instead: a
/// phantom arity or a wrong value at the call. `if`/`begin`/`match` are forward merges
/// that carry the full stack across, so only a back-edge loop triggers it. When a
/// later argument contains one, both the ordinary and the spliced arm spill every
/// argument to a local as it is lowered and reload them adjacent to the call.
///
/// Nested lambda bodies are separate lowered functions, so their loops never touch
/// this function's operand stack and are not counted (stop at the `Lambda`).
fn hir_contains_loop(h: &Hir) -> bool {
    match &h.kind {
        HirKind::While { .. } | HirKind::Loop { .. } => true,
        HirKind::Lambda { .. } => false,
        _ => {
            let mut found = false;
            h.for_each_child(|c| found |= hir_contains_loop(c));
            found
        }
    }
}

/// Does a later argument than the first lower a loop, so every argument must be
/// parked in a local across it (`hir_contains_loop`)?
fn spills_across_loop(args: &[CallArg]) -> bool {
    args.len() >= 2 && args.iter().skip(1).any(|a| hir_contains_loop(&a.expr))
}

impl<'a> Lowerer<'a> {
    /// Does a HIR `Return` node mint the result of the tail call being lowered?
    /// Then `lower_return`'s mint carries the whole return convention, and the
    /// post-`TailCall` fall-through retain would be a second, unbalanced
    /// reference (docs/impl/region/returnmint.md).
    fn return_mint_covers_here(&self) -> bool {
        self.current_hir_id
            .is_some_and(|id| self.return_minted_calls.contains(&id))
    }
    pub(in crate::lir::lower) fn lower_call(
        &mut self,
        func: &Hir,
        args: &[CallArg],
        is_tail: bool,
        call_signals: SignalBits,
    ) -> Result<Reg, String> {
        let has_splice = args.iter().any(|a| a.spliced);

        if has_splice {
            return self.lower_spliced_call(func, args, is_tail);
        }

        // === Common path: no spliced args ===
        // Check for intrinsic specialization
        let plain_args: Vec<&Hir> = args.iter().map(|a| &a.expr).collect();
        if let Some(result) = self.try_lower_intrinsic(func, &plain_args)? {
            return Ok(result);
        }

        let mut arg_regs = Vec::new();
        // Stash slots for the borrowed args' retained values. The callee's
        // owned-param release consumes a retain only when the callee is a
        // frame-replacing closure. A native tail callee borrows its args and
        // releases nothing, so the post-`TailCall` block it falls through to
        // consumes the retain itself. The stash keeps the retained value
        // addressable there: re-lowering the arg would re-read a cell a
        // callee-run closure (`apply`) may have reassigned, and release the
        // wrong value.
        let mut borrowed = BorrowedArgs::default();
        // If a LATER argument lowers a loop, its back-edge resets the operand
        // stack and drops any earlier argument value parked there. Park every
        // argument in a local as it is lowered and reload them adjacent to the
        // call, so no argument value survives on the operand stack across the loop.
        let spill_across_loop = spills_across_loop(args);
        let mut arg_spill_slots: Vec<Option<u16>> = Vec::new();
        // Regions an earlier argument of this tail call already MOVED. The
        // frame holds one reference per region, and the callee releases once
        // per owned parameter. So the move funds only the first occurrence, and
        // a later one must be minted exactly as a borrowed argument is
        // (docs/impl/region/rules.md).
        let mut moved_arg_regions: rustc_hash::FxHashSet<crate::hir::region::Region> =
            rustc_hash::FxHashSet::default();
        // An argument past the callee's fixed parameters is collected into the
        // rest parameter's fresh list instead of becoming an owned param.
        // That list's own allocation scan and surplus release balance it
        // without a mint, so a repeat landing there must NOT take one. Only a
        // callee this compilation resolved says so; anything else keeps the
        // mint, which is the leak-preserving direction.
        let rest_from = self
            .current_hir_id
            .and_then(|id| self.region_info.tail_callee_facts.get(&id))
            .map(|f| f.fixed_params);
        // A dynamic `emit` whose payload this body releases nowhere. The park
        // owes the body one reference of every value it yields, and position
        // decides the shape that carries it (docs/impl/region/park.md). A TAIL
        // call already mints one for a borrowed argument, which the suspending
        // exit leaves standing and the replayed fall-through releases. So only
        // a non-tail call owes a mint of its own. Routed through `borrowed`
        // below, whose retain / private stash / post-call release is the exact
        // shape `lower_emit` uses at the terminator.
        let emit_payload_arg = (!is_tail
            && self
                .current_hir_id
                .is_some_and(|id| self.region_info.borrowed_emit_payloads.contains(&id)))
        .then_some(crate::hir::region::EMIT_PAYLOAD_ARG);
        for (index, arg) in args.iter().enumerate() {
            // For a tail call, a BORROWED arg must be handed the callee a
            // fresh owning reference (`lower_tail_call` holds the ownership
            // argument). The retain must ORDER BEFORE the arg node's own
            // `emit_decrefs_for`. When the borrowed arg is a `@`-mutable param
            // read, that node's last-use release is a `DecrefCellRegion` of the
            // param's OWN cell. Its cascade frees the cell's contents, the very
            // value being moved, so a retain emitted after it would read a
            // freed page.
            // So defer this node's decrefs, emit the retain, then emit the
            // deferred decrefs — the retain now precedes the cell's cascade-free.
            //
            // A REPEATED owned argument takes the same treatment for a
            // different reason: the move handed over one reference and this
            // occurrence is a second owned parameter to release. Only an owned
            // occupant of a fixed parameter both consumes the move and can be
            // starved by an earlier one. A borrowed argument mints for itself,
            // and the collected list balances a rest position.
            let mut leaf_regions = rustc_hash::FxHashSet::default();
            if is_tail {
                self.arg_leaf_regions(&arg.expr, &mut leaf_regions);
            }
            let borrowed_leaf = is_tail && self.tail_arg_is_borrowed(&arg.expr);
            let takes_the_move = is_tail && !borrowed_leaf && rest_from.is_none_or(|n| index < n);
            let repeated =
                takes_the_move && leaf_regions.iter().any(|r| moved_arg_regions.contains(r));
            if takes_the_move && !repeated {
                moved_arg_regions.extend(leaf_regions);
            }
            let borrows = borrowed_leaf || repeated || emit_payload_arg == Some(index);
            // A leaf the runtime mints at the `TailCall`, for a closure callee
            // alone (docs/impl/region/handoff.md).
            let mints_late = borrowed_leaf && self.mints_late(&arg.expr);
            if borrows {
                self.deferred_decref_points.insert(arg.expr.id);
            }
            // The arms of a moved argument's branch record where they end, so
            // the call can release on each what only a sibling arm hands it
            // (docs/impl/region/operand.md).
            let mut arms: Vec<HirId> = Vec::new();
            if takes_the_move && !repeated {
                for (arm, elsewhere) in self.operand_arm_allocations(&arg.expr) {
                    let operand = arg.expr.id;
                    let arm_record = TailOperandArm { operand, elsewhere };
                    self.tail_operand_arms.insert(arm, arm_record);
                    arms.push(arm);
                }
            }
            let lowered = self.lower_expr(&arg.expr);
            for a in &arms {
                self.tail_operand_arms.remove(a);
            }
            let mut reg = lowered?;
            // Emit the retain HERE, while this arg's value is on top of the
            // operand stack. The emitter's `IncrefValueRegion` peeks the stack
            // top. Deferred until the remaining args and the func are pushed,
            // it would force `ensure_on_top` to `DupN` the value up, orphaning
            // it and corrupting the tail call's argument layout. A single-arg call tolerates a late incref; a
            // multi-arg tail call (for example a `(struct :k v …)` whose values are
            // cell-backed upvalues, as stdlib's export struct is) does not.
            // `IncrefValueRegion` does not pop, so the arg stays in place for
            // the rest of the arg/func pushes and the `TailCall`.
            if borrows {
                // A position past `Offer::LIMIT` has no late mint, and keeps
                // its retain here.
                let slot = self.fresh_local();
                let late = mints_late.then(|| Offer::new(index, slot)).flatten();
                if late.is_some() {
                    // The stash holds `nil` until the runtime mints the value,
                    // so a park before the call owes nothing there.
                    self.emit_nil_store(slot);
                } else {
                    self.emit(InstrRef::IncrefValueRegion { src: reg });
                    // Stash-and-reload: `StoreLocal` consumes the value (the
                    // emitter auto-pops), so reload it as the arg actually
                    // handed to the call — same value, layout intact.
                    self.emit(InstrRef::StoreLocal { slot, src: reg });
                    let reloaded = self.fresh_reg();
                    self.emit(InstrRef::LoadLocal {
                        dst: reloaded,
                        slot,
                    });
                    reg = reloaded;
                }
                borrowed.push(arg.expr.id, slot, late);
                self.deferred_decref_points.remove(&arg.expr.id);
                // A release by value may read the argument back into a fresh
                // register, which the call then passes.
                reg = self.emit_decrefs_for(arg.expr.id, Some(reg)).unwrap_or(reg);
            }
            // Park this argument off the operand stack (a `StoreLocal` auto-pops
            // it) so a later argument's loop cannot clobber it; the value flows
            // through the local unchanged, immediates included.
            if spill_across_loop {
                let slot = self.fresh_local();
                self.emit(InstrRef::StoreLocal { slot, src: reg });
                arg_spill_slots.push(Some(slot));
            } else {
                arg_spill_slots.push(None);
            }
            arg_regs.push(reg);
        }
        // Reload the parked arguments in order, so they sit on the stack below
        // the callee — the `[arg0..argN, func]` layout `Call` expects — freshly
        // loaded past the loop that would otherwise have clobbered them.
        for (i, slot) in arg_spill_slots.iter().enumerate() {
            if let Some(slot) = *slot {
                let reloaded = self.fresh_reg();
                self.emit(InstrRef::LoadLocal {
                    dst: reloaded,
                    slot,
                });
                arg_regs[i] = reloaded;
            }
        }
        // Lower the callee. A self-reference here lowers to `LoadSelf` (the
        // executing closure) exactly as in value position, so the call re-enters
        // the current code+env — the self-call re-dispatch (`lower_var`).
        let func_reg = self.lower_expr(func)?;

        // Determine if the compiler verified arity for this call.
        // True when the callee is a primitive binding that hasn't been
        // shadowed or mutated (the analyzer would have errored on arity
        // mismatch, so if compilation succeeded the arity is correct).
        let arity_checked = if let HirKind::Var(binding) = &func.kind {
            let bi = self.arena.get(*binding);
            bi.is_primitive
                && bi.is_immutable
                && !bi.is_mutated
                && self
                    .immutable_values
                    .get(binding)
                    .is_some_and(|v| v.is_native_fn())
        } else {
            false
        };

        if is_tail {
            let moves = self.tail_move_offers(func, args);
            let call = (arg_regs, func_reg, arity_checked);
            return self.lower_tail_call(func, args, call, borrowed, moves);
        }

        let dst = self.fresh_reg();
        let move_offers = self.call_move_offers(func, args);
        let moves = move_offers.offers();
        // A call needs the CPS suspending convention, a resumable
        // continuation, if the callee can SUSPEND and later RESUME. That is
        // every signal the fiber scheduler parks on and wakes: a plain yield,
        // an io request, and a structured-concurrency wait. SIG_ERROR /
        // SIG_HALT are excluded: they unwind or terminate, never resume.
        //
        // SIG_IO and SIG_WAIT matter on their own, because signal narrowing
        // can resolve an `(emit :io …)` / `(emit :wait …)` to just that bit.
        // That drops the SIG_YIELD that `emit`'s static signal carries. A
        // wrapper like `emit-wait` / `ev/join`, whose narrowed signal is
        // SIG_WAIT alone, would otherwise compile to a plain Call with no
        // continuation frame. The code after the wait, the whole async
        // scheduler's `handle-wait` path, would then be lost on resume.
        if call_signals.intersects(
            crate::signals::SIG_YIELD
                .union(crate::signals::SIG_DEBUG)
                .union(crate::signals::SIG_IO)
                .union(crate::signals::SIG_WAIT),
        ) {
            self.emit_alloc(|region| InstrRef::SuspendingCall {
                region,
                dst,
                func: func_reg,
                args: &arg_regs,
                arity_checked,
                moves,
            });
        } else {
            self.emit_alloc(|region| InstrRef::Call {
                region,
                dst,
                func: func_reg,
                args: &arg_regs,
                arity_checked,
                moves,
            });
        }
        // The body reference a dynamic `emit` park owes, released here. The
        // primitive parks at the instruction after this call, so this is the
        // continuation past the suspend. A fiber abandoned while suspended
        // never reaches this release, and the discard discharge stands in for
        // it (docs/impl/region/park.md). The stash is private to this site,
        // and the `LoadLocal`/`DecrefValueRegion` pair is push-pop-neutral
        // around the result the call left on top. Empty for every other
        // non-tail call: only the emit payload sets `borrowed` off tail
        // position.
        //
        // The nil stamp and the table entry are what make this release run
        // ONCE when the signal turns out to be terminal. There the catcher
        // consumes the delivery the raise minted, and this retain answers to
        // the continuation alone. A restart's replay reaches it, or, for a
        // fiber nobody restarts, the abandoned-frame walk off exactly this
        // table (docs/impl/region/unwind.md). A frame that takes both routes
        // reloads the stamp on the second and no-ops. A SUSPENDING raise
        // records the slot too and is unaffected: its parked payload is what
        // the walk protects, so the walk passes the slot over.
        for slot in borrowed.stash().iter() {
            self.emit_recorded_slot_value_release(slot);
        }
        // After ANF (`src/hir/anf.rs`), every consumer position
        // for a Call has a synthetic `Let` binding owning the
        // result. The enclosing `lower_let` / `lower_letrec` /
        // `lower_define` records `region_to_slot[r]` so
        // `emit_decrefs_for` at the Call's `decref_point` can emit
        // `LoadLocal slot + DecrefValueRegion` — no shadow
        // stash slot needed at the Call site.
        Ok(dst)
    }
}
