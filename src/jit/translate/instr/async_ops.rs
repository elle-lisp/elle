// audited: 2026-12-22
//! Lowering the destructure, type-test, syntax-view, struct read and key-presence, and array-mut instructions, and the spliced calls.
//!
//! docs/impl/jit.md

use super::*;

impl<'a> FunctionTranslator<'a> {
    /// Destructure, eval, and array-mut instructions (chain link).
    pub(super) fn translate_instr_async(
        &mut self,
        builder: &mut FunctionBuilder,
        instr: &InstrRef<'_>,
        region_id_const: cranelift_codegen::ir::Value,
    ) -> Result<bool, JitError> {
        match instr {
            InstrRef::LoadResumeValue { dst } => {
                // Resume goes through the interpreter. Emit NIL as dead code.
                let nil_t = builder.ins().iconst(I64, TAG_NIL as i64);
                let zero = builder.ins().iconst(I64, 0);
                self.def_var_pair(builder, dst.0, nil_t, zero);
            }

            InstrRef::MatchFail { dst, src } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let vm = self.vm_ptr.ok_or_else(|| {
                    JitError::InvalidLir("MatchFail without vm pointer".to_string())
                })?;
                let (rt, rp) =
                    self.call_helper_value_vm(builder, self.helpers.match_fail, st, sp, vm)?;
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::SyntaxView { dst, src } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let vm = self.vm_ptr.ok_or_else(|| {
                    JitError::InvalidLir("SyntaxView without vm pointer".to_string())
                })?;
                let (rt, rp) =
                    self.call_helper_value_vm(builder, self.helpers.syntax_view, st, sp, vm)?;
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::FirstDestructure { dst, src } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let vm = self.vm_ptr.ok_or_else(|| {
                    JitError::InvalidLir("FirstDestructure without vm pointer".to_string())
                })?;
                let (rt, rp) =
                    self.call_helper_value_vm(builder, self.helpers.first_destructure, st, sp, vm)?;
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::RestDestructure { dst, src } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let vm = self.vm_ptr.ok_or_else(|| {
                    JitError::InvalidLir("RestDestructure without vm pointer".to_string())
                })?;
                let (rt, rp) =
                    self.call_helper_value_vm(builder, self.helpers.rest_destructure, st, sp, vm)?;
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::ArrayMutRefDestructure { dst, src, index } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let idx_val = builder.ins().iconst(I64, *index as i64);
                let vm = self.vm_ptr.ok_or_else(|| {
                    JitError::InvalidLir("ArrayMutRefDestructure without vm pointer".to_string())
                })?;
                let func_ref = self
                    .module
                    .declare_func_in_func(self.helpers.array_ref_destructure, builder.func);
                let call = builder.ins().call(func_ref, &[st, sp, idx_val, vm]);
                let rt = builder.inst_results(call)[0];
                let rp = builder.inst_results(call)[1];
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::ArraySliceFrom { dst, src, index }
            | InstrRef::ArrayMutSliceFrom { dst, src, index } => {
                let helper = if matches!(instr, InstrRef::ArrayMutSliceFrom { .. }) {
                    self.helpers.array_mut_slice_from
                } else {
                    self.helpers.array_slice_from
                };
                let (st, sp) = self.use_var_pair(builder, src.0);
                let idx_val = builder.ins().iconst(I64, *index as i64);
                let vm = self.vm_ptr.ok_or_else(|| {
                    JitError::InvalidLir("an array slice without vm pointer".to_string())
                })?;
                let func_ref = self.module.declare_func_in_func(helper, builder.func);
                let call = builder.ins().call(func_ref, &[st, sp, idx_val, vm]);
                let rt = builder.inst_results(call)[0];
                let rp = builder.inst_results(call)[1];
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::IsArray { dst, src } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let (rt, rp) =
                    self.call_helper_value_unary(builder, self.helpers.is_array, st, sp)?;
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::IsArrayMut { dst, src } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let (rt, rp) =
                    self.call_helper_value_unary(builder, self.helpers.is_array_mut, st, sp)?;
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::IsStruct { dst, src } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let (rt, rp) =
                    self.call_helper_value_unary(builder, self.helpers.is_struct, st, sp)?;
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::IsStructMut { dst, src } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let (rt, rp) =
                    self.call_helper_value_unary(builder, self.helpers.is_struct_mut, st, sp)?;
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::ArrayMutLen { dst, src } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let (rt, rp) =
                    self.call_helper_value_unary(builder, self.helpers.array_len, st, sp)?;
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::StructGetOrNil { dst, src, key } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let (kt, kp) = self.translate_const(builder, *key);
                let vm = self.vm_ptr.ok_or_else(|| {
                    JitError::InvalidLir("StructGetOrNil without vm pointer".to_string())
                })?;
                let func_ref = self
                    .module
                    .declare_func_in_func(self.helpers.struct_get_or_nil, builder.func);
                let call = builder.ins().call(func_ref, &[st, sp, kt, kp, vm]);
                let rt = builder.inst_results(call)[0];
                let rp = builder.inst_results(call)[1];
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::StructHasKey { dst, src, key } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let (kt, kp) = self.translate_const(builder, *key);
                let (rt, rp) = self.call_helper_value_binary(
                    builder,
                    self.helpers.struct_has_key,
                    st,
                    sp,
                    kt,
                    kp,
                )?;
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::StructGetDestructure { dst, src, key } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let (kt, kp) = self.translate_const(builder, *key);
                let vm = self.vm_ptr.ok_or_else(|| {
                    JitError::InvalidLir("StructGetDestructure without vm pointer".to_string())
                })?;
                let func_ref = self
                    .module
                    .declare_func_in_func(self.helpers.struct_get_destructure, builder.func);
                let call = builder.ins().call(func_ref, &[st, sp, kt, kp, vm]);
                let rt = builder.inst_results(call)[0];
                let rp = builder.inst_results(call)[1];
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::StructRest {
                dst,
                src,
                exclude_keys,
            } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let vm = self.vm_ptr.ok_or_else(|| {
                    JitError::InvalidLir("StructRest without vm pointer".to_string())
                })?;
                let count = exclude_keys.len();
                let (exclude_ptr, count_val) = if count == 0 {
                    (builder.ins().iconst(I64, 0), builder.ins().iconst(I64, 0))
                } else {
                    let slot =
                        builder.create_sized_stack_slot(cranelift_codegen::ir::StackSlotData::new(
                            cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                            (count * 16) as u32,
                            0,
                        ));
                    for (i, key) in exclude_keys.iter().enumerate() {
                        let (kt, kp) = self.translate_const(builder, key);
                        store_value_slot(builder, slot, i as u32, kt, kp);
                    }
                    let ptr = builder.ins().stack_addr(I64, slot, 0);
                    let cnt = builder.ins().iconst(I64, count as i64);
                    (ptr, cnt)
                };
                let func_ref = self
                    .module
                    .declare_func_in_func(self.helpers.struct_rest, builder.func);
                let call = builder
                    .ins()
                    .call(func_ref, &[st, sp, exclude_ptr, count_val, vm]);
                let rt = builder.inst_results(call)[0];
                let rp = builder.inst_results(call)[1];
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::FirstOrNil { dst, src } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let (rt, rp) =
                    self.call_helper_value_unary(builder, self.helpers.first_or_nil, st, sp)?;
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::RestOrNil { dst, src } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let (rt, rp) =
                    self.call_helper_value_unary(builder, self.helpers.rest_or_nil, st, sp)?;
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::ArrayMutRefOrNil { dst, src, index } => {
                let (st, sp) = self.use_var_pair(builder, src.0);
                let idx_val = builder.ins().iconst(I64, *index as i64);
                let func_ref = self
                    .module
                    .declare_func_in_func(self.helpers.array_ref_or_nil, builder.func);
                let call = builder.ins().call(func_ref, &[st, sp, idx_val]);
                let rt = builder.inst_results(call)[0];
                let rp = builder.inst_results(call)[1];
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::Eval { .. } => {
                return Err(JitError::UnsupportedInstruction("Eval".to_string()));
            }

            InstrRef::ArrayMutExtend { dst, array, source } => {
                let (at, ap) = self.use_var_pair(builder, array.0);
                let (srt, srp) = self.use_var_pair(builder, source.0);
                let vm = self.vm_ptr.ok_or_else(|| {
                    JitError::InvalidLir("ArrayMutExtend without vm pointer".to_string())
                })?;
                let (rt, rp) = self.call_helper_value_binary_vm(
                    builder,
                    self.helpers.array_extend,
                    at,
                    ap,
                    srt,
                    srp,
                    vm,
                )?;
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::ArrayMutPush { dst, array, value } => {
                let (at, ap) = self.use_var_pair(builder, array.0);
                let (vt, vp) = self.use_var_pair(builder, value.0);
                let vm = self.vm_ptr.ok_or_else(|| {
                    JitError::InvalidLir("ArrayMutPush without vm pointer".to_string())
                })?;
                let (rt, rp) = self.call_helper_value_binary_vm(
                    builder,
                    self.helpers.array_push,
                    at,
                    ap,
                    vt,
                    vp,
                    vm,
                )?;
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::CallArrayMut {
                dst,
                func,
                args,
                args_region,
                ..
            } => {
                self.emit_charge(builder, Resumes::AtNode)?;
                let (ft, fp) = self.use_var_pair(builder, func.0);
                let (art, arp) = self.use_var_pair(builder, args.0);
                let vm = self.vm_ptr.ok_or_else(|| {
                    JitError::InvalidLir("CallArrayMut without vm pointer".to_string())
                })?;
                let args_region_const = builder.ins().iconst(I32, args_region.get() as i64);
                // call_array: (func_tag, func_payload, arr_tag, arr_payload, vm,
                // region_id, args_region)
                let (rt, rp) = self.call_helper_call_array(
                    builder,
                    ft,
                    fp,
                    art,
                    arp,
                    vm,
                    region_id_const,
                    args_region_const,
                    None,
                )?;
                self.def_var_pair(builder, dst.0, rt, rp);
            }

            InstrRef::TailCallArrayMut {
                func,
                args,
                args_region,
                defer_callee_release,
                deferred_release_slots,
                ..
            } => {
                self.emit_charge(builder, Resumes::AtNode)?;
                let (ft, fp) = self.use_var_pair(builder, func.0);
                let (art, arp) = self.use_var_pair(builder, args.0);
                let vm = self.vm_ptr.ok_or_else(|| {
                    JitError::InvalidLir("TailCallArrayMut without vm pointer".to_string())
                })?;
                let args_region_const = builder.ins().iconst(I32, args_region.get() as i64);
                // The releases this call strands past the frame replacement,
                // handed on as a `TailCall` hands its own
                // (docs/impl/region/relocate.md).
                let defer = TailDeferrals::of(*defer_callee_release, *deferred_release_slots);
                let (rt, rp) = self.call_helper_call_array(
                    builder,
                    ft,
                    fp,
                    art,
                    arp,
                    vm,
                    region_id_const,
                    args_region_const,
                    Some(defer),
                )?;
                self.emit_pop_then_return(builder, rt, rp)?;
                return Ok(true);
            }
            _ => return self.translate_instr_predicates(builder, instr),
        }
        Ok(false)
    }
}
