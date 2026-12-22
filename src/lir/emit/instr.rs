// audited: 2026-12-22
//! The emitter's instruction dispatch: what each frozen instruction writes into the bytecode, and what it does to the simulated stack.
//!
//! docs/impl/bytecode.md

use super::*;

impl Emitter {
    pub(super) fn emit_instr(&mut self, instr: &InstrRef<'_>, func: &LirView<'_>) {
        match instr {
            InstrRef::Const { dst, value } => {
                self.emit_const(*value);
                self.push_reg(*dst);
            }

            InstrRef::ValueConst { dst, value } => {
                let const_idx = self.bytecode.add_constant(*value);
                self.bytecode.emit(Instruction::LoadConst);
                self.bytecode.emit_u16(const_idx);
                self.push_reg(*dst);
            }

            InstrRef::MaterializeConst {
                dst,
                template,
                region,
            } => {
                // A heap literal (string, or quoted compound data) is an ordinary
                // allocation: emit the region slot, then the recursive template
                // inline in the (reclaimable) instruction stream — never a
                // pre-baked pool Value. The VM resolves the slot and
                // materializes a FRESH structure into that per-activation region.
                // A u32 byte-length prefix lets the disassembler skip the template
                // without decoding it. The frozen form holds the template as
                // `ConstTemplate::encode` wrote it, so the bytes copy through.
                self.bytecode.emit(Instruction::MaterializeConst);
                self.bytecode.emit_u32(region.get());
                let bytes = template.bytes();
                self.bytecode.emit_u32(bytes.len() as u32);
                for &b in bytes {
                    self.bytecode.emit_byte(b);
                }
                self.push_reg(*dst);
            }

            InstrRef::LoadLocal { dst, slot } => {
                self.bytecode.emit(Instruction::LoadLocal);
                self.bytecode.emit_u16(*slot);
                self.push_reg(*dst);
            }

            InstrRef::StoreLocal { slot, src } => {
                self.ensure_on_top(*src);
                self.bytecode.emit(Instruction::StoreLocal);
                self.bytecode.emit_u16(*slot);
                // StoreLocal pops the value, stores it, and pushes it back.
                // Auto-pop: consume the pushed-back value so stores are pure
                // side effects from the LIR's perspective.
                self.bytecode.emit(Instruction::Pop);
                self.pop();
            }

            InstrRef::LoadCapture { dst, index } => {
                if let Some(stack_slot) = Self::non_cell_local_slot(*index, func) {
                    // Non-cell locally-defined variable: use stack
                    self.bytecode.emit(Instruction::LoadLocal);
                    self.bytecode.emit_u16(stack_slot);
                } else {
                    self.bytecode.emit(Instruction::LoadUpvalue);
                    self.bytecode.emit_byte(0); // depth (currently unused)
                    self.bytecode.emit_u16(*index);
                }
                self.push_reg(*dst);
            }

            InstrRef::LoadCaptureRaw { dst, index } => {
                // Load without unwrapping cells - used for forwarding captures
                self.bytecode.emit(Instruction::LoadUpvalueRaw);
                self.bytecode.emit_byte(0); // depth (currently unused)
                self.bytecode.emit_u16(*index);
                self.push_reg(*dst);
            }

            InstrRef::LoadSelf { dst } => {
                // Pushes the executing closure from a runtime register — no
                // operand, no capture slot.
                self.bytecode.emit(Instruction::LoadSelf);
                self.push_reg(*dst);
            }

            InstrRef::StoreCapture { index, src } => {
                self.ensure_on_top(*src);
                if let Some(stack_slot) = Self::non_cell_local_slot(*index, func) {
                    // Non-cell locally-defined variable: use stack
                    self.bytecode.emit(Instruction::StoreLocal);
                    self.bytecode.emit_u16(stack_slot);
                } else {
                    self.bytecode.emit(Instruction::StoreUpvalue);
                    self.bytecode.emit_byte(0); // depth (currently unused)
                    self.bytecode.emit_u16(*index);
                }
                // Both StoreLocal and StoreUpvalue pop-then-push-back.
                // Auto-pop: consume the pushed-back value.
                self.bytecode.emit(Instruction::Pop);
                self.pop();
            }

            InstrRef::MakeClosure {
                dst,
                closure_id,
                captures,
                region,
            } => {
                self.ensure_all_on_top(captures);

                // The nested lambda's code object, written into the unit's
                // code region the first time a `MakeClosure` names it, and its
                // header registered in THIS code object's child table. The
                // instruction builds a fresh header over the payload per
                // execution (docs/impl/region/template.md).
                let header = self.lambda_header(*closure_id, captures.len());
                let proto_idx = self.bytecode.children.len() as u16;
                self.bytecode.children.push(header);

                // Emit MakeClosure instruction (region operand emitted first so the region is in place before the alloc)
                self.bytecode.emit(Instruction::MakeClosure);
                self.bytecode.emit_u32(region.get());
                self.bytecode.emit_u16(proto_idx);
                self.bytecode.emit_u16(captures.len() as u16);

                // Pop captures, push closure
                for _ in captures.iter() {
                    self.pop();
                }
                self.push_reg(*dst);
            }

            InstrRef::Call {
                dst,
                func,
                args,
                arity_checked,
                region,
                moves,
            }
            | InstrRef::SuspendingCall {
                dst,
                func,
                args,
                arity_checked,
                region,
                moves,
            } => {
                // Call expects: [arg1, arg2, ..., argN, func] on stack
                self.ensure_call_operands(args, *func);
                self.record_charge_site();
                if *arity_checked {
                    self.bytecode.emit(Instruction::CallChecked);
                } else {
                    self.bytecode.emit(Instruction::Call);
                }
                self.bytecode.emit_u16(args.len() as u16);
                self.bytecode.emit_u32(region.get());
                self.emit_offers(moves);
                let call_resume_ip = self.bytecode.current_pos();

                // Pop func and args from simulated stack
                self.pop(); // func
                for _ in args.iter() {
                    self.pop();
                }

                // Record call site metadata AFTER popping func/args, BEFORE
                // pushing result. This matches the interpreter's stack state
                // when a signal leaves the frame at a call: the Call
                // instruction has consumed its operands, the callee parked or
                // raised, and the interpreter saves the remaining stack.
                self.record_call_site(call_resume_ip, self.stack.clone(), true);

                self.push_reg(*dst);
            }

            InstrRef::TailCall {
                func,
                args,
                arity_checked,
                region,
                defer_callee_release,
                deferred_release_slots,
                borrowed_arg_slots,
                late_mints,
                moves,
                dst,
            } => {
                let total_values = args.len() + 1; // args + func
                self.ensure_call_operands(args, *func);
                self.record_charge_site();
                if *arity_checked {
                    self.bytecode.emit(Instruction::TailCallChecked);
                } else {
                    self.bytecode.emit(Instruction::TailCall);
                }
                self.bytecode.emit_u16(args.len() as u16);
                self.bytecode.emit_u32(region.get());
                self.emit_tail_deferrals(*defer_callee_release, deferred_release_slots);
                // The borrowed-argument stash slots, so a signal exit can
                // consume the retains the fall-through block below would have
                // (docs/impl/region/signalexit.md). A count byte then one u16
                // slot each, so a call with no borrowed argument — the
                // overwhelming majority — costs exactly the zero byte.
                // Truncated at 255: a longer argument list than any real call
                // has, whose tail keeps the over-keep the abandoned block
                // always had.
                let n = borrowed_arg_slots.len().min(u8::MAX as usize);
                self.bytecode.emit_byte(n as u8);
                for slot in borrowed_arg_slots.iter().take(n) {
                    self.bytecode.emit_u16(slot);
                }
                self.emit_offers(late_mints);
                // The offers to a native callee (docs/impl/send/detach.md).
                self.emit_offers(moves);
                // A callee that suspends parks this frame at the ip past the
                // call, where the fall-through block starts, over the operands
                // below the callee and its arguments.
                let below = self.stack.len() - total_values;
                self.record_call_site(
                    self.bytecode.current_pos(),
                    self.stack[..below].to_vec(),
                    true,
                );
                // Only a native callee reaches the fall-through block, and it
                // leaves its one result where the callee and arguments were.
                for _ in 0..total_values {
                    self.pop();
                }
                self.push_reg(*dst);
            }

            InstrRef::List {
                dst,
                head,
                tail,
                region,
            } => {
                // VM pops rest (top) then first (below), calls pair(first, rest).
                // Push head first (it becomes below = first), then tail (top = rest).
                self.ensure_on_top(*head);
                self.ensure_on_top(*tail);
                self.bytecode.emit(Instruction::Pair);
                self.bytecode.emit_u32(region.get());
                self.pop();
                self.pop();
                self.push_reg(*dst);
            }

            InstrRef::MakeArrayMut {
                dst,
                elements,
                region,
            } => {
                for elem in elements.iter() {
                    self.ensure_on_top(*elem);
                }
                self.bytecode.emit(Instruction::MakeArrayMut);
                self.bytecode.emit_u32(region.get());
                self.bytecode.emit_byte(elements.len() as u8);
                for _ in elements.iter() {
                    self.pop();
                }
                self.push_reg(*dst);
            }

            _ => self.emit_instr_destructure(instr),
        }
    }

    /// Leave a call's arguments on top of the stack in order, with the callee
    /// above them.
    fn ensure_call_operands(&mut self, args: &[Reg], func: Reg) {
        let operands: Vec<Reg> = args.iter().copied().chain([func]).collect();
        self.ensure_all_on_top(&operands);
    }

    /// A tail call's two release channels. First the callee flag: 1 ⇒ the
    /// runtime releases the callee closure's region when the new activation
    /// completes, the decref the frame replacement leaves dead. Then the
    /// closure-cycle merged arenas the call strands: a count byte, then one u32
    /// slot each. When the callee resolves to a closure at runtime the new
    /// activation adopts each slot's region; a native callee consumes none, and
    /// the live scope-exit `DecrefRegion`s free the arenas. A dropped slot would
    /// leak its arena, so a count past a byte refuses the compile. See
    /// `InstrRef::TailCall`.
    pub(super) fn emit_tail_deferrals(
        &mut self,
        defer_callee_release: bool,
        deferred_release_slots: &crate::lir::ArenaSlots<'_>,
    ) {
        self.bytecode
            .emit_byte(if defer_callee_release { 1 } else { 0 });
        let arenas = u8::try_from(deferred_release_slots.len())
            .expect("a tail call strands at most 255 merged arenas");
        self.bytecode.emit_byte(arenas);
        for slot in deferred_release_slots.iter() {
            self.bytecode.emit_u32(slot.get());
        }
    }

    /// A call's offers as a count byte, then each offer's `Offer::code`
    /// (docs/impl/bytecode.md). Each offer names its own position below
    /// `Offer::LIMIT`, so the count fits a byte.
    fn emit_offers(&mut self, offers: &crate::lir::Offers<'_>) {
        debug_assert!(offers.len() <= crate::lir::Offer::LIMIT);
        self.bytecode.emit_byte(offers.len() as u8);
        for offer in offers.iter() {
            for byte in offer.code() {
                self.bytecode.emit_byte(byte);
            }
        }
    }
}

mod destructure;
mod ops;
