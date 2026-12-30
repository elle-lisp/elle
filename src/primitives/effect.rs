// audited: 2026-12-29
//! `RegionEffect`: the region behavior a primitive declares, which the region solver and the declaration oracle read.
//!
//! docs/impl/region/effects.md

/// Declared region behavior of a primitive — the native-call analogue of the
/// region rules' opaque-call exception and escape list
/// (docs/impl/region/effects.md).
///
/// The region solver keys the opaque-call arg clique on this.
/// `Immediate`/`Fresh`/`PassThrough`/`Funnel`/`Opaque` calls record no
/// may-store edges between their heap arguments. `Stores` records directed
/// edges from the listed arguments only. `Mixed` and `Unknown` (the default)
/// keep the full mutual clique, the conservative worst case (over-keep, never
/// mis-free). `Sends` and `Delivers` mark the listed args as fiber-frontier
/// crossings for the ownership forest (the **send** Shared seed). They record
/// no edges, because each seam counts its own reference at runtime.
///
/// A declaration is a soundness claim, so it is checked forever. In debug
/// builds `dispatch_native_call` compares the declared effect against
/// `region_of(result)` after every normally-completing native call (the
/// declaration oracle), and panics on a lie, naming the primitive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionEffect {
    /// The result is always an immediate (int, float, bool, nil,
    /// keyword); no argument is stored anywhere that outlives the call.
    Immediate,
    /// A heap result is freshly allocated in the call's own result
    /// region; no argument is stored anywhere *outside* the result. The
    /// result MAY embed references to the arguments (`pair`, `list`,
    /// struct constructors) — those are alloc-scan counted (Rule 5), so
    /// an embedding constructor is `Fresh`, not `Stores`. (An immediate
    /// result — for example a nil error-path return — is always permitted; the
    /// claim constrains the heap case. Same for the variants below.)
    Fresh,
    /// A heap result is one of the arguments or a value living in an
    /// argument's region (or an immediate); no argument is stored.
    /// The dispatch pass-through retain hands the caller its counted
    /// reference.
    PassThrough,
    /// The listed (0-based) arguments may be stored into another
    /// argument or an external structure without a runtime count the
    /// solver can rely on. A heap result is fresh. Stores into the
    /// result are `Fresh` (alloc-scan counted); a funnel-storing native
    /// declares `Funnel`.
    Stores { args: &'static [usize] },
    /// The listed arguments go to a holder outside the region system that may
    /// outlive the activation: `chan/send`'s message to another fiber, by pointer
    /// under the single-threaded scheduler, and `ffi/callback`'s closure to C.
    /// The store is seam-counted, so the solver records NO edges. The body retains
    /// the argument's region once the handover succeeds (`EscapeSite::ChanSend`,
    /// `EscapeSite::FfiCallback`), or keeps the frame's reference where it took a
    /// move (`takes`). The receive (`release_received_message`) or the freed
    /// callback lowers it. A compile-time edge cannot carry this
    /// reference, because it is keyed on a region pair. At a real call site the
    /// channel or the signature is typically an upvalue, so no pair
    /// exists and no incref would be emitted
    /// (tests/impl/region-chan-send-owned-param-uaf.lisp,
    /// tests/impl/region-ffi-callback-closure-uaf.lisp). The *escape* of the
    /// argument is the escape analysis's fiber/send facet (`hir::escape`), the
    /// **send** half of the ownership forest's fiber-facet Shared seed. The
    /// distinction from `Stores` is the *frontier*: a `Stores` into a local
    /// aggregate is containment and stays an
    /// Owned-candidate; a `Sends` leaves the activation and cannot be Owned. A heap
    /// result is fresh (`chan/send` returns a fresh `[:ok]`), so the
    /// declaration oracle's result-side check is identical to `Stores`.
    Sends { args: &'static [usize] },
    /// Every argument store goes through the mutable-store funnel
    /// (arena.rs `push_with_incref`-style, runtime-counted), and the
    /// result may be fresh OR pass-through (`put` copies an immutable
    /// struct, returns a mutable one). No solver edges — a compile-time
    /// clique incref would double-count the funnel's runtime incref
    /// against the container's single free-time cascade decref (the
    /// `put`/`push` store probes in `tests/impl/oracle.lisp` pin the
    /// seam reclaiming). No result-side
    /// oracle constraint, exactly as `Mixed`.
    Funnel,
    /// Examined, and confirmed to store NO argument: every argument is read or
    /// copied out (into a Rust `String`/`Vec`, the kernel, a fresh structure),
    /// never retained uncounted. The result is non-fresh and non-pass-through.
    /// It lives in neither the call's own region nor an argument's, for example
    /// a value minted on the scheduler heap and delivered by a fiber resume
    /// (`subprocess/exec`'s process struct). `Mixed` minus the
    /// store: NO arg clique (nothing is stored, so the clique would only leak)
    /// and no result-side oracle constraint (the result may live anywhere).
    /// The clique is keyed on the *store*, not the result shape, so a no-store
    /// opaque-result native is `Opaque`, never `Mixed`
    /// (docs/impl/region/effects.md).
    Opaque,
    /// The listed (0-based) arguments are DELIVERED to another fiber — installed
    /// into that fiber's signal slot — and the result is unbounded. The fiber
    /// value installers declare it: `fiber/resume`'s resume value,
    /// `fiber/abort`'s and `fiber/cancel`'s error payload, `fiber/emit`'s
    /// emitted value. Each carries both properties `Mixed` conflates, so this
    /// variant answers them separately:
    ///
    /// - **No arg clique** (`Funnel`'s answer). Every install seam accounts for
    ///   its own reference at runtime. An install that OUTLIVES the call takes
    ///   the park-retain and records the `fiber → signal` outgoing edge
    ///   (`record_terminal_signal_park`). An install the next step CONSUMES is
    ///   a transient handover the caller's own parked frame keeps alive. A
    ///   compile-time incref would double-count the first against its single
    ///   free-time cascade decref and never balance the second.
    /// - **A fiber-frontier escape seed** for the listed args (`Sends`'s
    ///   answer): the value goes to a fiber this activation does not bound, so
    ///   it is never Owned by the installing subtree.
    /// - **An unbounded result** (`Opaque`'s answer): a resume hands back
    ///   whatever the resumed fiber yields, and an abort of a dead fiber hands
    ///   back a value read out of the fiber argument. No result-side oracle
    ///   check, and the walk records `result ⊒ each argument`.
    ///
    /// The distinction from `Sends` is who balances the seam's reference. A
    /// channel buffer is external to the region system and nothing cascades it,
    /// so `chan/send`'s seam retain IS the message's reference, and the receive
    /// lowers it. A fiber's signal slot is a scanned field of a region-managed
    /// fiber object, so an outliving install is balanced by the fiber's
    /// free-time signal scan (docs/impl/region/effects.md).
    Delivers { args: &'static [usize] },
    /// Examined, and the native stores arguments *uncounted* (the property
    /// the arg clique exists to cover) — and/or returns a result that is
    /// neither always-fresh nor always-pass-through. A positive declaration —
    /// "we read it; this is the honest worst case." A native that stores
    /// nothing but merely returns a non-fresh result is `Opaque`, not `Mixed`.
    Mixed,
    /// Nobody has looked (the default). Unexamined primitives, every
    /// plugin-supplied definition, and user-supplied functions.
    /// Operationally identical to `Mixed` (full arg clique, no oracle
    /// check); epistemically the declaration work queue.
    Unknown,
}
