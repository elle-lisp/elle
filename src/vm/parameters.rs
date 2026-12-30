// audited: 2026-12-30
//! Dynamic parameters: the binding a call to a parameter reads, the reference it hands back, and the frame that holds a run's arguments.
//!
//! docs/parameters.md
//! docs/impl/region/generations.md

use crate::hir::region::RuntimeRegion;
use crate::pipeline::CompileCtx;
use crate::value::fiber::ParamDepth;
use crate::value::{SymbolId, Value};

use super::core::VM;

/// The frame [`VM::bind_arguments`] pushed, which [`VM::unbind_arguments`]
/// takes back.
pub(super) struct BoundArguments {
    /// The frames below it.
    below: ParamDepth,
    /// The region the list lives in, held by one reference for the run.
    region: RuntimeRegion,
}

impl VM {
    /// Resolve a parameter's current value.
    ///
    /// Searches `param_frames` from top (most recent `parameterize`)
    /// to bottom. Returns the default if no binding is found.
    pub(crate) fn resolve_parameter(&self, id: u32, default: Value) -> Value {
        for (idx, frame) in self.fiber.param_frames.iter().enumerate().rev() {
            for &(param_id, value) in frame {
                if param_id == id {
                    // A binding resolved from the inherited baseline frame
                    // (index 0) is a seeded cross-fiber borrow; confirm its
                    // region is still live (debug builds). Bindings from inner
                    // `parameterize` frames are this fiber's own and carry no
                    // recorded borrow.
                    #[cfg(debug_assertions)]
                    if idx == 0 {
                        self.check_param_borrow_fresh(id);
                    }
                    #[cfg(not(debug_assertions))]
                    let _ = idx;
                    return value;
                }
            }
        }
        default
    }

    /// Call the parameter `(id, default)` with `nargs` arguments, on either tier
    /// and in either position: its value, with one reference for the caller.
    ///
    /// A resolve never allocates into the call's region, so the caller's release
    /// of the call's result consumes this retain rather than the binding frame's
    /// own reference. An immediate has no region, and costs nothing. A call with
    /// arguments raises an `arity-error` and answers `None`.
    pub(crate) fn call_parameter(
        &mut self,
        id: u32,
        default: Value,
        nargs: usize,
    ) -> Option<Value> {
        if nargs != 0 {
            self.set_error(
                "arity-error",
                format!("parameter call: expected 0 arguments, got {}", nargs),
            );
            return None;
        }
        let value = self.resolve_parameter(id, default);
        let heap = unsafe { &mut *self.heap_ptr };
        let region = crate::value::arena::region_of(heap, value);
        crate::value::arena::incref_for_escape(
            heap,
            region,
            crate::value::arena::EscapeSite::ParameterResolve,
        );
        Some(value)
    }

    /// Panic (debug builds) if the seeded borrow for parameter `id` points into
    /// a region freed since this fiber inherited it — the deref-site companion
    /// of the resume checkpoint. Reads only the generation counter, never the
    /// resolved value's page, so it cannot itself fault on a stale value
    /// (docs/impl/region/generations.md).
    #[cfg(debug_assertions)]
    fn check_param_borrow_fresh(&self, id: u32) {
        // SAFETY: `heap_ptr` is the VM's own region heap (a leaked Box, shared
        // per-thread, never moved); a shared read is the sanctioned split-borrow
        // access here, since `resolve_parameter` is `&self`. This is the same
        // heap that seeded the borrow, so the generations are comparable.
        let heap = unsafe { &*self.heap_ptr };
        for &(pid, r, gen) in &self.fiber.param_borrows {
            if pid == id {
                assert!(
                    heap.generation_raw(r.get()) == gen,
                    "stale param-snapshot borrow at deref: parameter {pid} resolved \
                     to a value in region {r}, which was freed since this fiber \
                     inherited it (docs/impl/region/generations.md, the \
                     uncounted-borrow check)"
                );
            }
        }
    }

    /// Bind `*arguments*` to this VM's `user_args`, for a run on the current
    /// fiber. `None` when there are no arguments, because the parameter's own
    /// default is the empty list, and when no stdlib defines the parameter.
    pub(super) fn bind_arguments(&mut self, cctx: &CompileCtx) -> Option<BoundArguments> {
        if self.user_args.is_empty() {
            return None;
        }
        let (id, _) = cctx
            .lookup_stdlib_value(SymbolId::of("*arguments*"))?
            .as_parameter()?;
        let below = self.fiber.param_depth();
        let args = self.user_args.clone();
        let heap = self.heap();
        let region = heap.new_runtime_region();
        let strings: Vec<Value> = args
            .iter()
            .map(|arg| crate::value::build::string(heap, arg, region))
            .collect();
        let list = crate::value::build::list(heap, strings, region);
        self.fiber.param_frames.push(vec![(id, list)]);
        Some(BoundArguments { below, region })
    }

    /// End the binding a run started with. A fiber that inherited the list
    /// holds a reference of its own, so the list lives as long as it is read.
    pub(super) fn unbind_arguments(&mut self, bound: BoundArguments) {
        self.fiber.unwind_params(bound.below);
        self.heap().decref_region(bound.region);
    }
}
