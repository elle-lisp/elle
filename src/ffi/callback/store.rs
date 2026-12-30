// audited: 2026-12-29
//! A live callback, the closure it holds, and the store that frees it once C has left it.
//!
//! docs/ffi/callbacks.md
//! docs/impl/region/effects.md

use super::CallbackData;
use crate::hir::region::RuntimeRegion;
use crate::value::arena::EscapeSite;
use crate::value::fiberheap::FiberHeap;
use crate::value::Value;
use std::collections::HashMap;

/// The reference a callback holds on its closure. No region holds the callback
/// store, so no free cascade reaches it, and the callback counts its own.
pub(super) struct ClosureHold {
    heap: *mut FiberHeap,
    /// The region the retain landed on, or `None` for a value of no region.
    root: Option<RuntimeRegion>,
}

impl ClosureHold {
    /// Retain what keeps `closure` allocated on `heap`.
    ///
    /// # Safety
    ///
    /// `heap` must stay live until the hold drops. A VM's heap outlives the VM,
    /// and the VM owns every hold.
    pub(super) unsafe fn take(heap: *mut FiberHeap, closure: Value) -> Self {
        let root = (*heap).retain_reclaim_root(closure, EscapeSite::FfiCallback);
        ClosureHold { heap, root }
    }
}

impl Drop for ClosureHold {
    fn drop(&mut self) {
        // SAFETY: `take`'s contract keeps the heap live.
        crate::value::arena::decref_region(unsafe { &mut *self.heap }, self.root);
    }
}

/// An active callback that keeps the libffi closure alive.
///
/// Dropping one frees all it owns. No C frame may be inside it then, which
/// [`CallbackStore`] sees to.
pub(crate) struct ActiveCallback {
    /// The libffi closure (owns the trampoline code page).
    pub(super) _closure: libffi::middle::Closure<'static>,
    /// The leaked userdata box, recovered on drop.
    pub(super) userdata_ptr: *mut CallbackData,
    /// The callable C function pointer address.
    pub code_ptr: usize,
    /// The reference that keeps the Elle closure allocated.
    pub(super) _hold: ClosureHold,
}

impl ActiveCallback {
    /// Whether a C frame is inside this callback's trampoline.
    fn is_running(&self) -> bool {
        // SAFETY: the box lives until this value drops.
        unsafe { (*self.userdata_ptr).running.get() > 0 }
    }
}

impl Drop for ActiveCallback {
    fn drop(&mut self) {
        // SAFETY: `create_callback` leaked this box, and only this recovers it.
        unsafe { drop(Box::from_raw(self.userdata_ptr)) };
    }
}

/// Storage for active callbacks, keyed by code pointer address.
#[derive(Default)]
pub(crate) struct CallbackStore {
    callbacks: HashMap<usize, ActiveCallback>,
    /// Callbacks the program freed while C was still inside them.
    leaving: Vec<ActiveCallback>,
}

impl CallbackStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert a callback and return its code pointer address.
    pub fn insert(&mut self, callback: ActiveCallback) -> usize {
        let ptr = callback.code_ptr;
        self.callbacks.insert(ptr, callback);
        ptr
    }

    /// Free the callback at `code_ptr`, and answer whether there was one. A
    /// callback that is running stays allocated until [`reap`](Self::reap).
    pub fn remove(&mut self, code_ptr: usize) -> bool {
        let Some(cb) = self.callbacks.remove(&code_ptr) else {
            return false;
        };
        if cb.is_running() {
            self.leaving.push(cb);
        } else {
            super::free_callback(cb);
        }
        true
    }

    /// Drop each freed callback that C has left. `ffi/call` asks once its C
    /// function has returned, so no frame of a dropped trampoline is on the stack.
    pub fn reap(&mut self) {
        self.leaving.retain(ActiveCallback::is_running);
    }
}
