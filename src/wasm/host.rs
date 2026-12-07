// audited: 2026-12-07
//! Wasmtime host state and primitive dispatch: everything the compiled module
//! reaches across the boundary for.
//!
//! docs/impl/wasm.md
//!
//! Two parts that are not dispatch live beside it: `host/frames.rs`, each
//! fiber's parked frames, and `host/io.rs`, what a top-level primitive's
//! I/O does when no scheduler is there to take it.
//!
//! The host state (`ElleHost`) lives in the Wasmtime `Store` and holds the
//! handle table heap objects are named by, the flattened primitive dispatch
//! table, the parameter frames of dynamic bindings, each fiber's parked
//! frames, and the module's dual-compiled code.
//!
//! Host functions are registered as Wasmtime imports under the "elle"
//! namespace. `rt_call` is the one a compiled call reaches: it resolves the
//! callee and dispatches on its runtime type, primitives included.

use crate::io::AnyBackend;
use crate::primitives::def::PrimitiveDef;
use crate::value::fiber::SignalBits;
use crate::value::Value;

use super::handle::HandleTable;

mod frames;
mod io;

pub use frames::{BytecodePark, ParkedFrame, WasmSuspensionFrame};

/// The module's dual-compiled code, used by spawn for cross-thread execution:
/// a code unit whose region holds one payload per closure, and the header over
/// each by table index.
///
/// `rt_make_closure` builds a closure's code object from that payload plus the
/// shape the WASM call supplies, and the OS-thread VM worker runs that code
/// object's bytecode. Everything the worker reads off the code object rides on
/// the payload — the child table a `MakeClosure` indexes, and the tables an
/// abandoned frame walks (src/wasm/tests/closure.rs).
pub struct ModuleCode {
    /// The unit holding the module's code region; `None` for a module that
    /// carries no dual-compiled code.
    unit: Option<crate::value::CodeUnit>,
    /// The header over each closure's dual-compiled payload, by table index.
    closures: Vec<crate::value::ClosureTemplate>,
    /// The code object `rt_make_closure` built for each table index, written
    /// once into the unit's region: the shape a call supplies is the lambda's
    /// own, so every call at one index answers the same one.
    built: Vec<Option<crate::value::ClosureTemplate>>,
}

impl ModuleCode {
    /// A module's dual-compiled code: `unit`, and `closures`, the header over
    /// each closure's payload by table index.
    pub fn new(unit: crate::value::CodeUnit, closures: Vec<Value>) -> Self {
        let closures: Vec<crate::value::ClosureTemplate> = closures
            .into_iter()
            .map(|h| (*crate::value::TemplateRef::region(h)).clone())
            .collect();
        ModuleCode {
            unit: Some(unit),
            built: vec![None; closures.len()],
            closures,
        }
    }

    /// No dual-compiled code: a standalone single-closure module's.
    pub fn none() -> Self {
        ModuleCode {
            unit: None,
            closures: Vec::new(),
            built: Vec::new(),
        }
    }

    /// The code object of the closure at `table_idx`, its code half off the
    /// module's payload and its shape half off `meta`
    /// (docs/impl/region/template.md). With no payload to copy it is written
    /// into `fallback`, the region of the closure that names it.
    pub fn code_object(
        &mut self,
        table_idx: usize,
        meta: crate::value::WasmClosureMeta,
        fallback: crate::value::CodeArena,
    ) -> crate::value::ClosureTemplate {
        if let Some(Some(code)) = self.built.get(table_idx) {
            return code.clone();
        }
        let parts = crate::value::PayloadParts::wasm_closure(self.closures.get(table_idx), meta);
        let Some(unit) = self.unit.as_ref().filter(|_| table_idx < self.built.len()) else {
            return crate::value::ClosureTemplate::new(fallback.write(parts));
        };
        let code = crate::value::ClosureTemplate::new(unit.arena().write(parts));
        self.built[table_idx] = Some(code.clone());
        code
    }
}

/// A pre-compiled standalone closure Module with its constant pool.
#[derive(Clone)]
pub struct PrecachedClosure {
    pub module: wasmtime::Module,
    pub const_pool: Vec<Value>,
    /// Byte offset where this closure's env stack must begin — above its widest
    /// args region so a wide call in its body cannot clobber its own env
    /// (`emit::env_stack_base_for_func`).
    pub env_stack_base: usize,
}

/// Default base address for the env stack in linear memory, used when a module's
/// widest args region and widest spill fit under it. A wider module raises it
/// per `emit::env_stack_base`. Each `call_wasm_closure` allocates a region starting
/// from the store's `env_stack_ptr`.
pub const ENV_STACK_BASE: usize = 4096;

/// A fiber the host is driving, and the authority that fiber carries.
///
/// The withheld set rides the same stack entry as the id because the capability
/// gate needs the set of the fiber whose body is running, and this tier never
/// installs that fiber as `vm.fiber` — the VM's own fiber stays the top-level
/// one for the whole drive. Two stacks pushed side by side could disagree about
/// which fiber is current; one entry cannot.
#[derive(Clone, Copy)]
pub struct DrivenFiber {
    /// `FiberHandle::id`, the key every per-fiber host table uses.
    pub id: usize,
    /// The driven fiber's `withheld` set, read where it is pushed.
    pub withheld: SignalBits,
}

impl DrivenFiber {
    pub fn new(id: usize, withheld: SignalBits) -> Self {
        DrivenFiber { id, withheld }
    }
}

/// Host state stored in the Wasmtime `Store<ElleHost>`.
pub struct ElleHost {
    /// Handle table for heap objects.
    pub handles: HandleTable,
    /// Flattened primitive dispatch table.
    /// Index = prim_id, value = &'static PrimitiveDef.
    pub primitives: Vec<&'static PrimitiveDef>,
    /// Constant pool for heap values referenced by the WASM module.
    /// Populated by create_store from the EmitResult.
    pub const_pool: Vec<Value>,
    /// Stack pointer for env allocation in linear memory.
    /// Each nested `call_wasm_closure` bumps this forward; on return it
    /// is restored. This prevents nested calls from overwriting each
    /// other's env regions.
    pub env_stack_ptr: usize,
    /// Parameter binding frames. Stack of frames, each frame is a vec
    /// of (parameter_id, value) pairs. PushParamFrame pushes a new
    /// frame; PopParamFrame pops.
    pub param_frames: Vec<Vec<(u32, Value)>>,
    /// Per-fiber parked frames. Keyed by fiber ID (FiberHandle pointer
    /// address). Each fiber's frames are independent — nested fiber
    /// resumes don't interfere with the parent fiber's frames.
    ///
    /// Frames are pushed to the back (innermost first during yield-through-call)
    /// and consumed from the front (innermost first during resume). This avoids
    /// the need for reversal.
    pub suspension_frames:
        std::collections::HashMap<usize, std::collections::VecDeque<ParkedFrame>>,
    /// Stack of active fiber IDs. Pushed when entering handle_fiber_resume,
    /// popped on exit. rt_yield and rt_load_saved_reg use the top entry
    /// to find the correct fiber's frame list.
    pub fiber_id_stack: Vec<DrivenFiber>,
    /// A pending child re-drive keyed by the PARENT fiber's ID. Set by
    /// `route_emit` when a `(fiber/resume child)` propagates `child`'s uncaught
    /// wait/io through the parent; consumed by `rt_yield` when it pushes the
    /// parent's continuation frame, stamping that frame's `redrive_child`. Between
    /// the two the parent's `fiber/resume` SuspendingCall is the only host call,
    /// so the mapping reaches exactly the right frame.
    pub pending_redrive: std::collections::HashMap<usize, Value>,
    /// Resume value passed by the scheduler (fiber/resume). Set before
    /// re-invoking a suspended function; consumed by rt_get_resume_value.
    pub resume_value: Option<(i64, i64)>,
    /// Mapping from const pool index → handle table index for heap values.
    /// Immediate values have 0 here (unused).
    pub pool_to_handle: Vec<u64>,
    /// The module's dual-compiled code. Populated from `EmitResult` so
    /// `rt_make_closure` can give a WASM closure a code object the bytecode VM
    /// can run after a spawn.
    pub closure_bytecodes: ModuleCode,
    /// Debug logging enabled (set once from the `wasm` trace keyword at
    /// construction).
    pub debug: bool,
    /// Lazily-initialized I/O backend for inline I/O execution.
    /// Created on first use, reused for subsequent I/O operations.
    io_backend: Option<AnyBackend>,
    /// Per-closure pre-compiled standalone Modules with their const pools.
    /// Indexed by table index (= ClosureId). When set, rt_call dispatches
    /// to the pre-compiled Module instead of call_indirect on the full table.
    pub precached_closures: Vec<Option<PrecachedClosure>>,
    /// The driving VM, threaded so host primitive calls build a VM-bearing
    /// `NativeCtx` (docs/impl/region/ctx.md). Set by every Store-creation site
    /// from the VM in scope (the lazy tier's `run_wasm` pointer, `eval_wasm_raw`'s
    /// own VM, or an enclosing wasm call's host); null only on a freshly
    /// constructed host before that install, which never runs a primitive.
    pub vm: *mut crate::vm::VM,
}

impl ElleHost {
    pub fn new() -> Self {
        let primitives = build_primitive_table();
        ElleHost {
            handles: HandleTable::new(),
            primitives,
            const_pool: Vec::new(),
            env_stack_ptr: ENV_STACK_BASE,
            param_frames: Vec::new(),
            suspension_frames: std::collections::HashMap::new(),
            fiber_id_stack: Vec::new(),
            pending_redrive: std::collections::HashMap::new(),
            resume_value: None,
            pool_to_handle: Vec::new(),
            closure_bytecodes: ModuleCode::none(),
            debug: crate::config::get().has_trace("wasm"),
            io_backend: None,
            precached_closures: Vec::new(),
            vm: std::ptr::null_mut(),
        }
    }
}

impl Default for ElleHost {
    fn default() -> Self {
        Self::new()
    }
}

impl ElleHost {
    /// Raw pointer to the driving instance's heap (`vm.heap_ptr`). The WASM host
    /// builds every result / env / error value on the instance's own heap, reached
    /// through the threaded VM. Non-null whenever wasm executes (the VM is set at
    /// store creation; a freshly constructed host runs no code before that).
    pub(crate) fn heap_ptr(&self) -> *mut crate::value::fiberheap::FiberHeap {
        unsafe { (*self.vm).heap_ptr }
    }

    /// Get the current fiber's ID from the stack, or 0 for top-level.
    pub fn current_fiber_id(&self) -> usize {
        self.fiber_id_stack.last().map(|f| f.id).unwrap_or(0)
    }

    /// The withheld set the capability gate tests a native call against: the
    /// fiber the host is driving, or `None` when it drives none and the caller
    /// falls back to the VM's own fiber (top-level code).
    pub fn current_withheld(&self) -> Option<SignalBits> {
        self.fiber_id_stack.last().map(|f| f.withheld)
    }

    /// The withheld set of the fiber whose body is running: the driven fiber,
    /// else `vm.fiber` for top-level code. The VM arrives as a parameter for the
    /// reason [`capability_denial`] gives.
    pub(in crate::wasm) fn calling_withheld(&self, vm: *mut crate::vm::VM) -> SignalBits {
        self.current_withheld()
            .unwrap_or_else(|| unsafe { (*vm).fiber.withheld })
    }

    /// The `NativeCtx` a native called from compiled code runs under. It
    /// carries the calling fiber's withheld set, because `vm.fiber` is not that
    /// fiber on this tier, and a fiber or thread the native starts inherits it.
    /// `region` is the call's fresh result region, minted by the caller so it
    /// can also reach `call_plugin`.
    pub(in crate::wasm) fn native_ctx<'h>(
        &self,
        vm: *mut crate::vm::VM,
        region: crate::hir::region::RuntimeRegion,
        heap: &'h mut crate::value::fiberheap::FiberHeap,
    ) -> crate::primitives::ctx::NativeCtx<'h> {
        crate::primitives::ctx::NativeCtx::with_region_vm_withheld(
            region,
            heap,
            vm,
            self.calling_withheld(vm),
        )
    }

    /// Convert a Value to its WASM representation (tag, payload).
    /// Immediate values pass through directly. Heap values get a handle.
    pub fn value_to_wasm(&mut self, value: Value) -> (i64, i64) {
        let (tag, payload) = value.to_bits();
        if value.is_heap() {
            // Heap: insert into handle table, payload becomes handle
            let handle = self.handles.insert(value);
            (tag as i64, handle as i64)
        } else {
            // Immediate: tag and payload pass through as-is
            (tag as i64, payload as i64)
        }
    }

    /// Install a module's constant pool. Each heap constant takes a handle up
    /// front, which `pool_to_handle` records at its pool index. An immediate
    /// takes none, so pool and handle indices diverge in a mixed pool.
    pub fn install_const_pool(&mut self, const_pool: Vec<Value>) {
        self.pool_to_handle = const_pool
            .iter()
            .map(|value| {
                if value.is_heap() {
                    self.handles.insert(*value)
                } else {
                    0
                }
            })
            .collect();
        self.const_pool = const_pool;
    }

    /// The WASM representation of const-pool entry `index`: an immediate
    /// passes through, and a heap value's payload is the handle `create_store`
    /// gave it.
    pub fn const_to_wasm(&self, index: usize) -> (i64, i64) {
        let value = self.const_pool[index];
        let (tag, payload) = value.to_bits();
        if value.is_heap() {
            (tag as i64, self.pool_to_handle[index] as i64)
        } else {
            (tag as i64, payload as i64)
        }
    }

    /// Convert WASM representation (tag, payload) back to a Value.
    /// Immediate values are reconstructed directly. Heap values are
    /// looked up in the handle table.
    pub fn wasm_to_value(&self, tag: i64, payload: i64) -> Value {
        let carried = Value::from_bits(tag as u64, payload as u64);
        if carried.is_heap() {
            self.handles.get(payload as u64)
        } else {
            carried
        }
    }

    /// Dispatch a primitive call.
    ///
    /// `prim_id` indexes into the flattened primitive table.
    /// `args` are already-marshaled Values.
    /// Returns (signal_bits, result_value).
    pub fn call_primitive(&mut self, prim_id: u32, args: &[Value]) -> (SignalBits, Value) {
        let def = self.primitives[prim_id as usize];
        if let Some(denial) = capability_denial(self, self.vm, def, args) {
            return denial;
        }
        let heap = unsafe { &mut *self.heap_ptr() };
        // Mint the boundary's fresh result region explicitly so it can be both
        // threaded to `call_plugin` (the plugin region slot — no `NativeCtx`
        // region getter survives) and owned by the ctx the native body uses. The
        // VM comes from the host (`self.vm`), so a re-entrant primitive reaches it
        // through `ctx.vm()` (docs/impl/region/ctx.md).
        let region = heap.new_runtime_region();
        let mut ctx = self.native_ctx(self.vm, region, heap);
        if std::ptr::fn_addr_eq(def.func, crate::plugin_api::PLUGIN_SENTINEL) {
            crate::plugin_api::call_plugin(def, &mut ctx, args, region)
        } else {
            (def.func)(&mut ctx, args)
        }
    }

    /// Settle the signal a native call returned, before the call's caller sees
    /// it: answer a query on the driving VM, then run top-level I/O inline.
    ///
    /// A query (`SIG_QUERY`, raised by `vm/config`, the `compile/*` primitives
    /// and the rest) asks the VM something only it can answer. The interpreter
    /// and the JIT answer it through `VM::dispatch_query`, and so does this
    /// tier; left unanswered, the query pair would unwind the program as an
    /// error. Every host path that runs a native settles its result here.
    pub fn settle_native_signal(&mut self, bits: SignalBits, value: Value) -> (SignalBits, Value) {
        let (bits, value) = if bits.intersects(crate::value::fiber::SIG_QUERY) && !self.vm.is_null()
        {
            let vm = unsafe { &mut *self.vm };
            let heap = unsafe { &mut *self.heap_ptr() };
            let mut ctx = crate::primitives::ctx::Alloc::boundary(heap);
            vm.dispatch_query(&mut ctx, value)
        } else {
            (bits, value)
        };
        self.maybe_execute_io(bits, value)
    }

    /// Resolve a parameter's current value by walking param_frames.
    pub fn resolve_parameter(&self, id: u32, default: Value) -> Value {
        for frame in self.param_frames.iter().rev() {
            for &(param_id, value) in frame {
                if param_id == id {
                    return value;
                }
            }
        }
        default
    }
}

/// Trait for host types that can prepare WASM closure environments.
/// Implemented by both ElleHost (full-module mode) and TieredHost (per-closure mode).
pub trait WasmEnvHost {
    fn env_stack_ptr(&self) -> usize;
    fn set_env_stack_ptr(&mut self, ptr: usize);
    fn value_to_wasm(&mut self, value: Value) -> (i64, i64);
    /// Raw pointer to the driving instance's heap, so the generic env builder
    /// allocates capture cells on the instance's own heap (`vm.heap_ptr`).
    fn heap_ptr(&self) -> *mut crate::value::fiberheap::FiberHeap;
}

impl WasmEnvHost for ElleHost {
    fn env_stack_ptr(&self) -> usize {
        self.env_stack_ptr
    }
    fn set_env_stack_ptr(&mut self, ptr: usize) {
        self.env_stack_ptr = ptr;
    }
    fn value_to_wasm(&mut self, value: Value) -> (i64, i64) {
        self.value_to_wasm(value)
    }
    fn heap_ptr(&self) -> *mut crate::value::fiberheap::FiberHeap {
        ElleHost::heap_ptr(self)
    }
}

/// The capability denial a native call owes the calling fiber, or `None` when
/// that fiber may make the call.
///
/// Every host path that reaches a native asks this before it runs the
/// primitive, so this tier gates on the same `fiber.withheld` the interpreter
/// and the JIT gate on (`VM::capability_blocked`, src/vm/signal.rs). The
/// requirement includes the argument-derived bits, so `io/submit` is denied for
/// the operation its request carries rather than for the `:error` it declares.
///
/// The fiber asked is the one the HOST is driving, not `vm.fiber`. This tier
/// runs a resumed fiber's body without installing it on the VM, so the VM's own
/// fiber stays the top-level one throughout and answers only for top-level code
/// (`ElleHost::calling_withheld`).
///
/// The VM arrives as a parameter: the full-module host passes `ElleHost::vm`,
/// and the tiered host passes its own `vm` (`TieredHost`, src/wasm/lazy.rs),
/// which names the same driving VM as the `ElleHost` it wraps.
///
/// The payload is the shared `{:error :capability-denied …}` struct, which the
/// caller hands back as the call's own signal. Nothing retains it here: the
/// handle table `value_to_wasm` inserts it into is this tier's escape route for
/// every value a call returns, where the interpreter's denial path instead
/// retains the payload's region for the escape into `fiber.signal`.
pub(in crate::wasm) fn capability_denial(
    host: &ElleHost,
    vm: *mut crate::vm::VM,
    def: &'static PrimitiveDef,
    args: &[Value],
) -> Option<(SignalBits, Value)> {
    let blocked = crate::vm::VM::capability_blocked_for(host.calling_withheld(vm), def, args);
    let vm = unsafe { &mut *vm };
    if blocked.is_empty() {
        return None;
    }
    let heap_ptr = vm.heap_ptr;
    let payload = {
        let mut ctx = crate::primitives::ctx::Alloc::new(unsafe { &mut *heap_ptr });
        crate::vm::VM::build_denial_payload(&mut ctx, def, blocked, args, vm.symbols())
    };
    Some((blocked, payload))
}

/// The WASM host's dispatch table (index = `prim_id`). This is the canonical
/// registry snapshot, so the host resolves a `prim_id` to the SAME def an
/// immediate native-fn `Value{TAG_NATIVE_FN, prim_id}` names — one prim_id space
/// across the value representation, the WASM emitter, and host dispatch.
fn build_primitive_table() -> Vec<&'static PrimitiveDef> {
    crate::primitives::prim_table_snapshot()
}

/// Build a name → `prim_id` lookup for the WASM emitter, over the canonical
/// registry table — so the ids the emitter bakes agree with the host's dispatch
/// table and the immediate native-fn payloads.
pub fn build_primitive_id_map() -> std::collections::HashMap<String, u32> {
    let mut map = std::collections::HashMap::new();
    for (id, def) in crate::primitives::prim_table_snapshot().iter().enumerate() {
        let id = id as u32;
        map.insert(def.name.to_string(), id);
        for alias in def.aliases {
            map.insert((*alias).to_string(), id);
        }
    }
    map
}
