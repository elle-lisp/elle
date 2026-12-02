// audited: 2026-12-02
//! MLIR tier-2 compilation entry point.
//!
//! docs/impl/mlir.md
//!
//! A GPU-eligible closure whose call count reaches the MLIR threshold
//! compiles through MLIR → LLVM for optimized native execution.
//! The MLIR cache is lazily initialized on first use.

use crate::value::{Value, SIG_ERROR};

use super::core::VM;

impl VM {
    /// The compiles this VM's MLIR tier has run, which the rig reads.
    pub fn mlir_stats(&self) -> crate::mlir::MlirStats {
        self.mlir_cache
            .as_ref()
            .map(|c| c.stats())
            .unwrap_or_default()
    }

    /// Try MLIR compilation/dispatch for a GPU-eligible closure.
    ///
    /// Returns `Some(())` if MLIR handled the call, or `None` to fall through
    /// to the Cranelift/interpreter path. A handled call leaves its result on
    /// the stack, or raises as any handler does: the error in `fiber.signal`
    /// and a `nil` placeholder where the result goes. `calls` is the count
    /// `call_inner` took, this call included.
    pub(super) fn try_mlir_call(
        &mut self,
        closure: &crate::value::Closure,
        args: &[Value],
        calls: usize,
    ) -> Option<()> {
        // Only GPU-eligible closures qualify for MLIR
        if !closure.template.is_gpu_candidate() {
            return None;
        }

        let bytecode_ptr = closure.template.bytecode().as_ptr();
        let num_captures = closure.template.num_captures() as u16;

        // Build capture_types bitmask from the closure's environment.
        let mut capture_types: u64 = 0;
        for i in 0..num_captures as usize {
            let v = closure.env[i];
            if v.as_float().is_some() {
                capture_types |= 1u64 << i;
            } else if v.as_int().is_none() {
                return None; // non-numeric capture — fall through
            }
        }

        // Build param_types bitmask: bit i = 1 means param i is Float.
        let mut param_types: u64 = 0;
        for (i, v) in args.iter().enumerate() {
            if v.as_float().is_some() {
                param_types |= 1u64 << i;
            } else if v.as_int().is_none() {
                return None; // non-numeric arg — fall through
            }
        }

        let sig = crate::mlir::MlirSig {
            captures: capture_types,
            params: param_types,
        };
        let cache = self
            .mlir_cache
            .get_or_insert_with(crate::mlir::MlirCache::new);
        if cache.contains(bytecode_ptr, sig) {
            return self.run_mlir_cached(closure, bytecode_ptr, args, sig);
        }
        if cache.is_rejected(bytecode_ptr, sig) {
            return None;
        }

        if calls < self.runtime_config.mlir.threshold() {
            return None;
        }

        // Full LIR instruction walk (only for hot functions).
        // Use the stricter MLIR-CPU eligibility check: the return register
        // must round-trip through i64 correctly.
        let lir = closure.template.lir()?;
        if !lir.is_mlir_cpu_eligible() {
            return None;
        }

        // Compile via MLIR. The entry, compiled or rejected, pins the
        // closure's code region, so its key keeps naming this function.
        let pin = crate::value::CodePin::of(self.heap(), &closure.template);
        let cache = self.mlir_cache.as_mut().unwrap();
        match cache.compile(pin.clone(), &lir, num_captures, sig) {
            Ok(_name) => {
                if crate::config::get().has_trace("jit") {
                    eprintln!(
                        "[mlir] compiled: {}",
                        closure.template.name().unwrap_or("<anon>")
                    );
                }
                self.run_mlir_cached(closure, bytecode_ptr, args, sig)
            }
            Err(e) => {
                // Cache rejection so we don't retry on every call
                self.mlir_cache.as_mut().unwrap().reject(pin, sig);
                if crate::config::get().has_trace("jit") {
                    eprintln!(
                        "[mlir] failed {}: {}",
                        closure.template.name().unwrap_or("<anon>"),
                        e
                    );
                }
                None // fall through to Cranelift
            }
        }
    }

    /// Execute a cached MLIR function, unboxing captures+args and reboxing the result.
    ///
    /// Returns:
    /// - `None` — MLIR can't handle this call (non-numeric arg or cache miss);
    ///   caller should fall through to Cranelift/interpreter.
    /// - `Some(())` — handled: the result on the stack, or a raise, the error in
    ///   `fiber.signal` and a `nil` placeholder on the stack.
    fn run_mlir_cached(
        &mut self,
        closure: &crate::value::Closure,
        bytecode_ptr: *const u8,
        args: &[Value],
        sig: crate::mlir::MlirSig,
    ) -> Option<()> {
        let num_captures = closure.template.num_captures();

        // Unbox captures + args: ints pass through, floats bitcast f64→i64.
        let mut i64_args: Vec<i64> = Vec::with_capacity(num_captures + args.len());

        // Captures first
        for i in 0..num_captures {
            let v = closure.env[i];
            if sig.captures & (1u64 << i) != 0 {
                i64_args.push(v.as_float()?.to_bits() as i64);
            } else {
                i64_args.push(v.as_int()?);
            }
        }

        // Then params
        for (i, v) in args.iter().enumerate() {
            if sig.params & (1u64 << i) != 0 {
                i64_args.push(v.as_float()?.to_bits() as i64);
            } else {
                i64_args.push(v.as_int()?);
            }
        }

        let cache = self.mlir_cache.as_ref().unwrap();
        match cache.call(bytecode_ptr, &i64_args, sig) {
            Some(Ok(result)) => {
                // Rebox based on the compiled function's return type.
                let val = match cache.return_type(bytecode_ptr, sig) {
                    Some(crate::mlir::ScalarType::Float) => {
                        Value::float(f64::from_bits(result as u64))
                    }
                    Some(crate::mlir::ScalarType::Bool) => Value::bool(result != 0),
                    _ => Value::int(result),
                };
                self.fiber.stack.push(val);
                Some(())
            }
            Some(Err(_)) => {
                let err = self.escaping_error("mlir-error", "MLIR execution failed".to_string());
                self.fiber.signal = Some((SIG_ERROR, err));
                self.fiber.stack.push(Value::NIL);
                Some(())
            }
            None => None,
        }
    }
}
