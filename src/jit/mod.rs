// audited: 2026-12-22
// docs/impl/jit.md
//! Cranelift JIT compilation of LIR functions, and the types every stage of it
//! shares.
//!
//! ## Architecture
//!
//! ```text
//! LirView -> JitCompiler -> Cranelift IR -> Native code -> JitCode
//! ```
//!
//! A polymorphic or yielding function compiles like any other — the runtime
//! dispatch helper handles an arbitrary callable, and a callee that suspends
//! leaves through the yield side-exit. What `JitCompiler::compile` refuses is
//! listed there.
//!
//! ## Calling Convention
//!
//! JIT-compiled functions use this calling convention:
//!
//! ```ignore
//! type JitFn = unsafe extern "C" fn(
//!     env: *const Value,      // closure environment (captures array)
//!     args: *const Value,     // arguments array
//!     nargs: u32,             // number of arguments
//!     vm: *mut VM,            // pointer to VM (for calls, fiber access)
//!     self_tag: u64,          // the executing closure's own Value, tag half
//!     self_payload: u64,      // and its payload half
//! ) -> JitValue;
//! ```
//!
//! The last two parameters carry the executing closure as a `Value`, which is
//! what makes the self-tail-call optimization possible: a tail call compares its
//! callee against that pair, and on a match updates the argument variables and
//! jumps to the loop header instead of calling `elle_jit_tail_call`. So a
//! self-recursive tail call is a native loop.

mod calls;
mod children;
mod code;
mod compiler;
mod data;
pub(crate) mod dispatch;
mod fastpath;
mod helpers;
pub(crate) mod registry;
mod runtime;
mod stats;
mod suspend;
mod translate;
mod value;
mod vtable;
pub(crate) mod worker;

pub use children::{ChildTable, OwnedChildTable};
pub use code::JitCode;
pub use compiler::JitCompiler;
pub use dispatch::{TAIL_CALL_SENTINEL, YIELD_SENTINEL};
pub(crate) use stats::CompileCost;
pub use stats::JitStats;
#[cfg(feature = "ablation")]
pub use translate::fuel::ablation::{charge_shape, set_charge_shape, ChargeShape};
pub use value::JitValue;

use std::fmt;

/// The capability bundle threaded to the JIT intrinsic fast-path helpers
/// (`elle_jit_put`/`del`/`has`/`push`/`string_push`/`bytes_push`/`freeze`/`thaw`).
///
/// Those helpers run the same `PrimFn` bodies as the interpreter, so they need a
/// VM-bearing `NativeCtx`. A JIT function always runs under one specific VM, and
/// threading it explicitly through the helper ABI keeps the VM dependency visible
/// in the signature — which lets two embedded instances coexist in one process,
/// each helper reaching its own instance's VM. The compiled function's prologue
/// (`compiler/translate.rs`) builds a `JitCtx` in a stack slot — holding the
/// driving VM, its 4th entry parameter — and the intrinsic emit sites thread its
/// address to each helper, which resolves the VM from it (docs/impl/region/ctx.md).
///
/// `#[repr(C)]` with the VM at offset 0, so the prologue's raw `stack_store` of
/// the `vm` pointer lands on the `vm` field.
#[repr(C)]
pub(crate) struct JitCtx {
    vm: *mut crate::vm::VM,
}

// The prologue stores the VM pointer at offset 0 of the JitCtx stack slot; this
// pins that the `vm` field lives there (the coupling cranelift cannot type-check).
const _: () = assert!(
    std::mem::offset_of!(JitCtx, vm) == 0,
    "JIT prologue stores the driving VM at offset 0 of the JitCtx slot"
);

impl JitCtx {
    /// Build over the driving VM. Non-null by construction — a JIT function
    /// always runs under a VM. Test-only: in compiled code the prologue
    /// materializes the equivalent stack slot directly.
    #[cfg(test)]
    #[inline]
    pub(crate) fn new(vm: *mut crate::vm::VM) -> Self {
        debug_assert!(!vm.is_null(), "JitCtx requires a non-null VM");
        JitCtx { vm }
    }

    /// The driving VM pointer (non-null).
    #[inline]
    pub(crate) fn vm(&self) -> *mut crate::vm::VM {
        self.vm
    }
}

/// The two deferral channels a tail call carries to `elle_jit_tail_call` or
/// `elle_jit_tail_call_array`: the callee closure's own region, and the static
/// slot of each merged closure-cycle arena (see `InstrRef::TailCall`). A frame-replacing tail call strands every
/// one of those releases, and the activation that runs the callee takes them
/// over (docs/impl/region/relocate.md).
///
/// They cross the C ABI as a flag and a run of slots, and travel as one named
/// pair rather than as bare arguments a call site could swap.
#[derive(Clone, Copy)]
pub(crate) struct TailDeferrals<'a> {
    /// 1 when the new activation takes over the callee closure's own release.
    pub(crate) callee: u32,
    /// The merged arenas' static slots.
    pub(crate) arenas: crate::lir::ArenaSlots<'a>,
}

impl<'a> TailDeferrals<'a> {
    /// Read the pair off a tail call's own fields.
    pub(crate) fn of(defer_callee_release: bool, arenas: crate::lir::ArenaSlots<'a>) -> Self {
        TailDeferrals {
            callee: u32::from(defer_callee_release),
            arenas,
        }
    }

    /// The pair a tail-call helper reads off the C ABI: the flag, and
    /// `arenas_len` slots at `arenas_ptr`.
    ///
    /// # Safety
    ///
    /// `arenas_ptr` holds `arenas_len` words that outlive `'a`, or `arenas_len`
    /// is 0. The compiled caller spills them to a slot of its frame
    /// (`spill_arena_slots`), which outlives the helper's call.
    pub(crate) unsafe fn from_abi(callee: u32, arenas_ptr: *const u32, arenas_len: usize) -> Self {
        let arenas: &[u32] = if arenas_len == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(arenas_ptr, arenas_len) }
        };
        TailDeferrals {
            callee,
            arenas: crate::lir::ArenaSlots::new(arenas),
        }
    }
}

/// JIT compilation error
#[derive(Debug, Clone)]
pub enum JitError {
    /// Instruction not supported by JIT
    UnsupportedInstruction(String),
    /// Cranelift compilation failed
    CompilationFailed(String),
    /// Invalid LIR structure
    InvalidLir(String),
    /// The VM that asked for the compile dropped its worker first.
    Abandoned,
}

impl fmt::Display for JitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JitError::UnsupportedInstruction(name) => {
                write!(f, "JIT: unsupported instruction: {}", name)
            }
            JitError::CompilationFailed(msg) => write!(f, "JIT compilation failed: {}", msg),
            JitError::InvalidLir(msg) => write!(f, "JIT: invalid LIR: {}", msg),
            JitError::Abandoned => write!(f, "JIT: the VM that asked for the compile is gone"),
        }
    }
}

impl std::error::Error for JitError {}

/// Record of a closure that was rejected from JIT compilation.
/// One entry per closure template, deduplicated by bytecode pointer.
#[derive(Debug, Clone)]
pub struct JitRejectionInfo {
    /// The function's name: its LIR's, or its code object's label where
    /// lowering named none. `None` only for a compile given no name.
    pub name: Option<String>,
    /// Why the JIT rejected this closure.
    pub reason: JitError,
    /// How many of this function's compiles came back rejected: 1 while the
    /// negative cache holds, and more only if something re-submitted it.
    pub attempts: usize,
    /// Pin on the code region of the code object whose bytecode this
    /// rejection is keyed by (docs/impl/jit.md): while the
    /// entry lives, the address cannot be reused by a different function, so
    /// the negative cache can never wrongly block a new function from
    /// compiling, and the attempt count can never pass to one.
    _pin: Option<crate::value::CodePin>,
}

impl JitRejectionInfo {
    /// Build the record of a first rejected compile of the function `name`,
    /// pinning the code region it is keyed by. `pin` is `None` only when the
    /// submission's pin was already lost (a worker result with no matching
    /// pending entry).
    pub fn new(name: Option<String>, reason: JitError, pin: Option<crate::value::CodePin>) -> Self {
        JitRejectionInfo {
            name,
            reason,
            attempts: 1,
            _pin: pin,
        }
    }
}
