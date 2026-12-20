// audited: 2026-12-20
//! The `compile/lir` query: a closure's LIR, or a unit compiled from source, answered in the data form.
//!
//! docs/spec/form.md

use super::*;

impl VM {
    /// `(compile/lir closure)` answers the closure's own LIR. `(compile/lir
    /// source name)` compiles a unit through the file front end, as
    /// `compile/dumps` does, and answers each of its functions as a struct in
    /// the data form.
    ///
    /// The registry comes back as it was. A signal the source declares is
    /// named while the answer is built, and spends no user bit after it.
    pub(super) fn dispatch_compile_lir(
        &mut self,
        ctx: &mut crate::primitives::ctx::Alloc,
        arg: Value,
    ) -> (SignalBits, Value) {
        let prim = "compile/lir";
        let parts = match Self::query_args(ctx, arg, prim, "(closure) or (source name)", 1) {
            Ok(parts) => parts,
            Err(refusal) => return refusal,
        };
        if let [closure] = parts.as_slice() {
            return self.closure_lir(ctx, *closure, prim);
        }
        let (source, name) = match Self::source_and_name(ctx, arg, prim) {
            Ok(pair) => pair,
            Err(refusal) => return refusal,
        };
        let baseline = crate::signals::registry::snapshot_registry();
        let answer = self.with_compiler(ctx, prim, |symbols, cctx| {
            let module = crate::pipeline::compile_file_to_lir(&source, symbols, cctx, &name)?;
            Ok::<_, crate::error::LError>(crate::dump::form::unit(ctx, symbols, &module))
        });
        crate::signals::registry::restore_registry(baseline);
        match answer {
            Ok(Ok(unit)) => (SIG_OK, unit),
            Ok(Err(err)) => (SIG_ERROR, ctx.error_from("compile-error", &err)),
            Err(refusal) => refusal,
        }
    }

    /// `(compile/lir closure)` — the LIR the closure's code object holds, read
    /// rather than compiled, so the answer is the code that runs.
    fn closure_lir(
        &mut self,
        ctx: &crate::primitives::ctx::Alloc,
        closure: Value,
        prim: &str,
    ) -> (SignalBits, Value) {
        let Some(closure) = closure.as_closure() else {
            let msg = format!("{prim}: expected a closure, got {}", closure.type_name());
            return (SIG_ERROR, ctx.error("type-error", msg));
        };
        if self.symbols_ptr.is_null() {
            let msg = format!("{prim}: symbol table not available (not set in context)");
            return (SIG_ERROR, ctx.error("runtime-error", msg));
        }
        // The table is reached through this VM, as eval reaches it.
        let symbols = unsafe { &mut *self.symbols_ptr };
        (
            SIG_OK,
            crate::dump::form::closure(ctx, symbols, &closure.template),
        )
    }
}
