// audited: 2026-12-29
//! Arena allocation layer.
//!
//! docs/impl/region/rules.md
//!
//! Every funnel here takes the `FiberHeap` it allocates on and names the
//! `RuntimeRegion` the value is born in, so a value's region and heap are visible
//! in its signature (the honesty invariant). Every region is mortal and
//! RC-reclaimable.
//!
//! Allocation paths:
//!
//! - `alloc()` / `alloc_region_slice()` — mint a fresh mortal region on `heap`
//!   and allocate into it (single-object test/builder scaffolding).
//! - `alloc_in_region()` (+ its slice twin) — allocate into a caller-resolved
//!   [`RuntimeRegion`] on `heap`.

use super::heap::HeapObject;
use super::Value;
use crate::hir::region::RuntimeRegion;
use crate::value::fiberheap::FiberHeap;

mod macroscope;
mod root;
pub use macroscope::*;
pub use root::*;

// ── No-region allocation (fresh mortal region per call) ─────────────
//
// `alloc` mints a fresh mortal region on `heap` per object and allocates into it,
// for single-object `Value` builders that have no region to thread (test
// scaffolding). The value's owner governs the region's lifetime. Slice-backed
// builders (`string`/`array`/`bytes`/`set`) go through `value::build::*` instead,
// so their payload slice and header share one region
// (docs/impl/region/model.md).

/// Allocate a single heap object into a freshly-minted region on `heap`. For
/// objects with no `RegionSlice` payload (a slice would land in a different fresh
/// region — a UAF; slice-backed ctors use `value::build::*`).
pub fn alloc(heap: &mut FiberHeap, obj: HeapObject) -> Value {
    let region_id = heap.new_runtime_region();
    heap.alloc_in_region(obj, region_id)
}

/// Allocate a `RegionSlice` into a freshly-minted region on `heap`.
/// A convenience for test scaffolding (the external test crates build closure
/// env slices through it); production code resolves a region and uses
/// `alloc_region_slice_in_region`. The freshly-minted region is the slice's
/// own. A caller that embeds it in a header must build that header in the SAME
/// region (`alloc_region_slice_in_region` + `alloc_in_region`) when the value
/// will be reclaimed. The bare ctors that must co-locate go through
/// `value::build::*` instead.
pub fn alloc_region_slice<T: Copy + 'static>(
    heap: &mut FiberHeap,
    items: &[T],
) -> super::region_slice::RegionSlice<T> {
    let region_id = heap.new_runtime_region();
    heap.alloc_region_slice_in_region(items, region_id)
}

// ── Explicit-region allocation (compiler-resolved literal regions) ──
//
// A heap literal is an ordinary allocation born in its OWN solver-assigned
// region: `MaterializeConst` resolves that static slot to a physical
// `RuntimeRegion` per activation and materializes a fresh value into it. These
// take the region explicitly, like `MakeArrayMut`/`List`, so the literal is born
// in the right region (docs/impl/region/rules.md).

/// Allocate a heap object into an explicit, caller-resolved mortal region.
pub fn alloc_in_region(heap: &mut FiberHeap, obj: HeapObject, region: RuntimeRegion) -> Value {
    heap.alloc_in_region(obj, region)
}

/// Allocate a `RegionSlice` into an explicit, caller-resolved mortal region.
pub fn alloc_region_slice_in_region<T: Copy + 'static>(
    heap: &mut FiberHeap,
    items: &[T],
    region: RuntimeRegion,
) -> super::region_slice::RegionSlice<T> {
    heap.alloc_region_slice_in_region(items, region)
}

// The root region and the process-root registry are `FiberHeap` fields
// (`root_region` / `process_roots`), so two embedded instances each govern their
// own. The accessors live on `FiberHeap`; `arena::root` operates through them.

/// No-op — heap values are reclaimed by region RC, not individually dropped.
/// # Safety
/// Always safe (no-op). Kept for API compatibility.
#[inline]
pub unsafe fn drop_heap(_value: Value) {}

// ── Runtime RC tracking ─────────────────────────────────────────────

/// Classify the region a heap value lives in. Returns `None` for non-heap
/// values (immediates) and for heap pointers not owned by any tracked region;
/// `Some(r)` for the mortal [`RuntimeRegion`] (id ≥ 2) the value lives in.
///
/// Every runtime RC decision reads a value's region through this funnel. So it
/// carries the debug-build stale-deref generation check
/// (docs/impl/region/generations.md): a value whose region was freed panics here
/// deterministically instead of yielding a recycled id.
pub fn region_of(heap: &FiberHeap, val: Value) -> Option<RuntimeRegion> {
    if !val.is_heap() {
        return None;
    }
    #[cfg(test)]
    RESOLVED.with(|n| n.set(n.get() + 1));
    #[cfg(debug_assertions)]
    if let Some(reason) = val.malformed_reason() {
        panic!(
            "region_of: a malformed value reached the RC funnel — {reason}: tag=0x{:x} payload=0x{:x}",
            val.to_bits().0, val.payload
        );
    }
    let ptr = val.as_heap_ptr()?;
    let rid = heap.region_of_ptr(ptr);
    RuntimeRegion::new(rid)
}

/// Region of a value for call-result retain/release, seeing through a
/// mutable-capture wrapper.
///
/// A mutable, captured binding (`@x`) holds its value inside a
/// `CaptureCell`, which lives in its own region with its own
/// `DecrefRegion` at the binding's scope end. The call-result a binding
/// is initialized from, however, is the value *inside* the cell — that
/// is the region the value-based `IncrefValueRegion`/`DecrefValueRegion`
/// must target. Targeting the cell's own region instead double-frees it
/// (the cell's `DecrefRegion` frees it a second time) and leaks the inner
/// value. Unwrap one level so retain/release reach the wrapped value.
pub fn result_region_of(heap: &FiberHeap, val: Value) -> Option<RuntimeRegion> {
    if val.is_capture_cell() {
        // The unwrap reads the cell's page, so a debug build classifies the
        // cell itself first. A cell whose region was freed then panics as a
        // stale deref of the cell (docs/impl/region/generations.md), not as a
        // malformed inner value read off a recycled page.
        #[cfg(debug_assertions)]
        let _ = region_of(heap, val);
        if let Some(inner) = val.capture_cell_get() {
            return region_of(heap, inner);
        }
    }
    region_of(heap, val)
}

/// Increment a region's reference count. `None` (a non-heap value's absent
/// region, that is an immediate) is a no-op. Every `RuntimeRegion` is mortal and
/// RC-tracked, so a present region always reaches the store.
pub fn incref_region(heap: &mut FiberHeap, id: Option<RuntimeRegion>) {
    let Some(r) = id else {
        return;
    };
    heap.incref_region(r);
}

/// The exhaustive set of Rule 5 escape sites — every place a runtime
/// reference-count is *raised* because a value escapes the scope it was born
/// in. This enum is the escape-site list Rule 5 asks for
/// (docs/impl/region/rules.md), and the RC half is correct only when the list
/// is complete. Every runtime escape incref goes through [`incref_for_escape`],
/// so `git grep EscapeSite` enumerates the whole set in one place. A missing
/// arm is a missing incref (a use-after-free); a spurious one is a leak.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscapeSite {
    /// A value stored into a mutable container (push/put/add/insert, or a
    /// same-cell rebind) — paired with `decref_removed_element` on removal.
    MutableStore,
    /// A capture cell's contents replaced (`UpdateCapture` / `StoreUpvalue`).
    CaptureStore,
    /// Immutable contents built at runtime point into another region (cons /
    /// list / array construction cross-region edge; the `IncrefRegion` opcode).
    ImmutableContents,
    /// A native pass-through result (`first`/`rest`/`get` …) that lives in a
    /// different region than the call allocated.
    NativeCallResult,
    /// A collection-as-function call-index result (`(arr i)` / `(m :k)`) that
    /// borrows a co-located or stored element from the collection's region
    /// rather than allocating fresh. It is the Rule-5 pass-through for the
    /// `call_collection` path, as `NativeCallResult` is for `get`/`first`.
    CollectionCallResult,
    /// A `(param)` call returns a value bound in the dynamic-binding frame.
    ParameterResolve,
    /// A heap value moved into a closure call as a non-captured argument. The
    /// caller hands the owned-param callee one owning reference (the callee
    /// releases it value-based at the param's `decref_point`). Raised only on
    /// the NON-tail closure path (`build_closure_env`); a tail call is a pure
    /// move (no incref) and the callee still releases. Natives never take this
    /// incref — they borrow args and the caller's own decref reclaims them.
    CallArgument,
    /// A function's tail result handed to its caller (`IncrefValueRegion` — the
    /// prediction-free return convention; the caller's `DecrefValueRegion`
    /// consumes it).
    ReturnValue,
    /// A message enqueued into a channel buffer (`chan/send`). The buffer is
    /// external to the region system, and no free-time cascade balances it.
    /// So this retain IS the message's reference while it rides the buffer;
    /// `release_received_message` lowers it as the receive takes the message
    /// out (docs/impl/region/effects.md).
    ChanSend,
    /// The closure an `ffi/callback` pointer runs. C and the VM's callback store
    /// hold it, and no cascade reaches either, so this retain IS the closure's
    /// reference until the callback is freed (docs/impl/region/effects.md).
    FfiCallback,
    /// A yielded / suspended value escapes into `fiber.signal`.
    SuspendEscape,
    /// An emitted value the scheduler holds via `fiber.signal` past the
    /// matching compiler-emitted `DecrefRegion`.
    EmitEscape,
    /// A child's parked payload re-installed as the propagating fiber's own
    /// `signal` (`fiber/propagate`). The install is a fresh park, so it owes the
    /// delivery reference its resumer's result release consumes — the child's
    /// park funded its own resumer, not this one (docs/impl/region/park.md).
    PropagateEscape,
    /// An error payload injected into a paused fiber's `signal` by `fiber/abort`
    /// or `fiber/refuse`. The payload belongs to the CALLER, whose own reference
    /// answers the caller's argument release alone — no raise minted a delivery
    /// for it. This retain is that delivery, and whichever consumer the injected
    /// error reaches releases it (docs/impl/region/effects.md).
    AbortDelivery,
    /// A child fiber's set-once terminal result, park-retained until the fiber
    /// is freed (released by the signal scan — asymmetric, docs/impl/region/rules.md).
    TerminalSignal,
    /// A resume value delivered into a frame parked at a suspending PRIMITIVE
    /// call. The primitive never returns, so its `Return` mint never runs and
    /// the resume value takes the place of the result the continuation's
    /// compiler-emitted release consumes — this retain is that missing mint
    /// (docs/impl/region/park.md).
    ResumeDelivery,
    /// A value a host keeps reading past the run that produced it, registered
    /// as a process root while the host holds no owning reference to hand over
    /// (`RootRef::Mint`). The registry is external to the region system in the
    /// way a channel buffer is: no free-time cascade reaches it. So this retain
    /// IS the root's reference, and the teardown sweep's decref lowers it
    /// (docs/impl/region/rules.md).
    ProcessRoot,
    /// A heap value in a child fiber's inherited dynamic-parameter baseline,
    /// retained at the seed until the fiber is freed (released by the Fiber
    /// content scan's baseline walk — the terminal-signal shape;
    /// docs/impl/region/park.md).
    ParamBaseline,
    /// An operand of a submitted I/O operation, retained by the pending table
    /// for as long as the operation is in flight. The table is runtime-side
    /// state no free-time cascade reaches, the position a channel buffer is in.
    /// So this retain IS the operand's reference while the operation runs, and
    /// the entry's disposal lowers it (`OperandHold`, docs/impl/io/inflight.md).
    IoSubmit,
}

impl EscapeSite {
    fn as_str(self) -> &'static str {
        match self {
            EscapeSite::MutableStore => "mutable-store",
            EscapeSite::CaptureStore => "capture-store",
            EscapeSite::ImmutableContents => "immutable-contents",
            EscapeSite::NativeCallResult => "native-call-result",
            EscapeSite::CollectionCallResult => "collection-call-result",
            EscapeSite::ParameterResolve => "parameter-resolve",
            EscapeSite::CallArgument => "call-argument",
            EscapeSite::ReturnValue => "return-value",
            EscapeSite::ChanSend => "chan-send",
            EscapeSite::FfiCallback => "ffi-callback",
            EscapeSite::SuspendEscape => "suspend-escape",
            EscapeSite::EmitEscape => "emit-escape",
            EscapeSite::PropagateEscape => "propagate-escape",
            EscapeSite::AbortDelivery => "abort-delivery",
            EscapeSite::TerminalSignal => "terminal-signal",
            EscapeSite::ResumeDelivery => "resume-delivery",
            EscapeSite::ProcessRoot => "process-root",
            EscapeSite::ParamBaseline => "param-baseline",
            EscapeSite::IoSubmit => "io-submit",
        }
    }
}

/// Raise `region`'s RC for a Rule 5 escape — the single funnel every runtime
/// escape incref flows through. Behaviorally identical to [`incref_region`];
/// `site` is the audit tag (it is what makes the escape-site set greppable) and
/// the `--trace=rc` label. `None` (a non-heap value) is a no-op.
#[inline]
pub fn incref_for_escape(heap: &mut FiberHeap, region: Option<RuntimeRegion>, site: EscapeSite) {
    if let Some(r) = region {
        if crate::config::get().has_trace("rc") {
            eprintln!("[trace:rc] incref_for_escape({r}) [{}]", site.as_str());
        }
    }
    incref_region(heap, region);
}

/// The Rule 5 "pass-through retain" ([`EscapeSite::NativeCallResult`]) shared
/// by every site that runs a native/intrinsic body into a freshly-minted
/// per-call region: `dispatch_native_call` and the conditionally-allocating
/// intrinsic opcode handlers (`%put`/`%del`/`%string-push`).
///
/// The body's result can land in a region OTHER than the `minted` one: a
/// pass-through such as `first`/`get`, or an in-place `%put` on an `@struct`
/// that returns its argument. Then hand the caller exactly one owning reference
/// to the result's runtime region. The caller's `DecrefValueRegion` balances it
/// instead of freeing a region owned elsewhere. A *fresh* result (already in
/// `minted`) needs no retain: its allocation rc=1 is the handoff. An immediate
/// result has no region, so the incref no-ops.
#[inline]
pub fn pass_through_retain(heap: &mut FiberHeap, value: Value, minted: RuntimeRegion) {
    let result_region = region_of(heap, value);
    if result_region != Some(minted) {
        incref_for_escape(heap, result_region, EscapeSite::NativeCallResult);
    }
}

/// Decrement a region's reference count. `None` (an immediate) is a no-op
/// (symmetric with [`incref_region`]); every present `RuntimeRegion` reaches
/// the store.
pub fn decref_region(heap: &mut FiberHeap, id: Option<RuntimeRegion>) {
    let Some(r) = id else {
        return;
    };
    heap.decref_region(r);
}

/// The region a store of `val` into `container` counts: `val`'s own region,
/// unless that is the container's. A reference from a region to itself is counted
/// by neither half of the store funnel, exactly as the allocation scan and the
/// free cascade skip it (docs/impl/region/rules.md). An immediate has no
/// region to count.
fn counted_store_region(heap: &FiberHeap, container: Value, val: Value) -> Option<RuntimeRegion> {
    let r = region_of(heap, val)?;
    if region_of(heap, container) == Some(r) {
        None
    } else {
        Some(r)
    }
}

/// Track a store that replaces `old` with `new` inside `container`.
pub fn rebind_stored_element(heap: &mut FiberHeap, container: Value, old: Value, new: Value) {
    mutate::rebind_counted(heap, container, old, new, EscapeSite::MutableStore);
}

/// Track adding `val` to `container`.
pub fn incref_inserted_element(heap: &mut FiberHeap, container: Value, val: Value) {
    let r = region_of(heap, val);
    if crate::config::get().has_trace("rc") && val.is_heap() {
        eprintln!(
            "[trace:rc] incref_inserted_element: val_type={} region={:?}",
            val.type_name(),
            r
        );
    }
    debug_assert!(
        !val.is_heap() || r.is_some(),
        "incref_inserted_element: heap value has no region — page header missing or corrupt"
    );
    let counted = counted_store_region(heap, container, val);
    incref_for_escape(heap, counted, EscapeSite::MutableStore);
}

/// Track removing `val` from `container`.
pub fn decref_removed_element(heap: &mut FiberHeap, container: Value, val: Value) {
    let counted = counted_store_region(heap, container, val);
    decref_region(heap, counted);
}

/// The room a growing store of `container` claims: an extent in the region of
/// `heap` whose pages hold the shell. A write that fits the capacity never
/// calls it, so it resolves no region. Panics, naming `funnel`, when no region
/// of `heap` holds the shell: one another thread's heap owns, which a
/// cross-thread channel delivers.
fn growth_room<'h, T: Copy + 'static>(
    heap: &'h mut FiberHeap,
    container: Value,
    funnel: &'static str,
) -> impl FnOnce(usize) -> *mut T + 'h {
    move |n| {
        let region = heap.owning_region_of(container).unwrap_or_else(|| {
            panic!(
                "{funnel}: the {} lies in no region of this heap, so it cannot \
                 grow (docs/impl/mutable.md)",
                container.type_name()
            )
        });
        heap.alloc_room_in_region::<T>(n, region)
    }
}

mod bytes;
mod graphemes;
mod mutate;
pub use bytes::*;
pub use graphemes::*;
pub use mutate::*;

// ── Utility ─────────────────────────────────────────────────────────

/// Get a reference to a heap object from a Value.
///
/// # Safety
/// The Value must be a heap pointer (is_heap() returns true).
#[inline]
pub unsafe fn deref(value: Value) -> &'static HeapObject {
    let ptr = value.as_heap_ptr().unwrap() as *const HeapObject;
    let obj = &*ptr;
    // Tag/object agreement: the Value's tag bits must match the heap
    // object's discriminant. A mismatch is the canonical signature
    // of a use-after-free: the original allocation was freed (region
    // teardown, slab reuse) and the same address was repurposed for
    // a different HeapObject variant. The stale Value still has the
    // original tag but the memory now holds something else.
    //
    // If you hit this in debug, walk back to find what freed the region
    // while a Value still referenced it.
    // The first 8-byte block of the payload is dumped so a UAF panic
    // shows what's actually at the slot. All-zero is a slot `--trace=scrub`
    // blanked when its region died (docs/impl/region/model.md). Anything else
    // is a slot a later region reused for its own object. Without it the
    // variant reported by `type_name()` is misleading — a zero-filled slot
    // reads as whichever variant Rust's enum repr assigns to the
    // all-zero discriminant.
    // Compute the diagnostic only on mismatch — keep the happy path (every
    // deref in debug builds) free of the free-log lookup + allocation.
    #[cfg(debug_assertions)]
    if value.to_bits().0 != obj.value_tag() {
        let attribution = crate::value::fiberheap::freelog::describe(value.payload as usize)
            .unwrap_or_else(|| "free-log empty (run with --trace=free)".to_string());
        panic!(
            "tag/object mismatch — use-after-free? value.tag=0x{:x} object={} \
             (variant's expected tag=0x{:x}) payload=0x{:x} first8=0x{:016x}; \
             {}\n    expansion context: {}; \
             see docs/impl/region/diagnostics.md",
            value.to_bits().0,
            obj.type_name(),
            obj.value_tag(),
            value.payload,
            unsafe { *(value.payload as *const u64) },
            attribution,
            crate::value::fiberheap::freelog::context(),
        );
    }
    obj
}

// ── Test helpers ────────────────────────────────────────────────────
//
// Each takes the heap explicitly. A test with no VM in scope leaks one via
// [`leaked_test_heap`]; a test with a `VM`/`Runtime`/`TestHeap` passes that
// instance's heap.

/// Leak a fresh `FiberHeap` for a test that needs a raw heap pointer with no VM
/// in scope. Leaked deliberately, like [`crate::vm::VM::new`]'s private heap:
/// values built on it stay valid for the test process.
#[cfg(test)]
pub fn leaked_test_heap() -> *mut FiberHeap {
    Box::leak(Box::new(FiberHeap::new()))
}

/// Run `f`. A thin seam kept so test bodies read uniformly; test values are
/// built through an explicit heap (`TestHeap` / [`leaked_test_heap`]), so it
/// installs nothing.
#[cfg(test)]
pub fn with_test_region<R>(f: impl FnOnce() -> R) -> R {
    f()
}

/// Allocate a heap object into a fresh region on `heap`, returning (value, region).
#[cfg(test)]
pub fn alloc_in_fresh_region(
    heap: &mut FiberHeap,
    obj: super::heap::HeapObject,
) -> (Value, RuntimeRegion) {
    let rid = heap.new_runtime_region();
    let val = heap.alloc_in_region(obj, rid);
    (val, rid)
}

#[cfg(test)]
thread_local! {
    static RESOLVED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The heap values [`region_of`] has classified on this thread, so a test can
/// show that a write resolved no region.
#[cfg(test)]
pub fn regions_resolved() -> u64 {
    RESOLVED.with(std::cell::Cell::get)
}

/// Get the RC of a region on `heap`.
#[cfg(test)]
pub fn region_rc(heap: &FiberHeap, id: RuntimeRegion) -> u32 {
    heap.region_rc(id)
}

/// Release one reference to a region on `heap`, freeing it at RC 0.
#[cfg(test)]
pub fn decref_if_present(heap: &mut FiberHeap, id: RuntimeRegion) {
    heap.decref_region_if_present(id);
}

#[cfg(test)]
mod tests;
