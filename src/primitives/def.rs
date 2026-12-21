// audited: 2026-12-20
//! Primitive definition type for declarative registration.
//!
//! docs/cookbook/primitives.md
//! docs/impl/region/effects.md
//!
//! Each primitive module exports a `static PRIMITIVES: &[PrimitiveDef]`
//! table. `register_primitives` iterates all tables to register
//! primitives with the VM and build the metadata maps. `Doc` and
//! `PrimitiveMeta` live in `defmeta.rs`, and `RegionEffect` in `effect.rs`.

use crate::signals::Signal;
use crate::value::types::{Arity, PrimFn};
use crate::value::Value;

pub use crate::primitives::defmeta::{Doc, PrimitiveMeta};
pub use crate::primitives::effect::RegionEffect;

/// Statically known return type of a primitive, consumed by type
/// inference (`hir::typeinfer`).
///
/// This is the single source of truth: inference reads it through
/// `registration::def_by_symbol` instead of keeping a parallel
/// name→type string table that silently drifts when primitives are
/// renamed, aliased, or added. `Unknown` (the default) means "no
/// static claim" — inference falls back to Top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetType {
    /// Not statically known (the default).
    Unknown,
    Int,
    Float,
    Bool,
    String,
    /// Mutable string (`@string`). Sound only for a primitive that *always*
    /// yields a mutable string (the `@string` constructor builds fresh). A
    /// coercion that inherits the argument's mutability is NOT a clean
    /// `Mutable*`/immutable return type, which is why `bytes` and `@bytes`
    /// override their argument's.
    MutableString,
    Keyword,
    Bytes,
    MutableBytes,
    Array,
    MutableArray,
    Struct,
    MutableStruct,
    Set,
    MutableSet,
    /// A fiber, on every normally-completing path (`fiber/new`). Beside type
    /// inference, the ownership forest reads this. A declared-`Fiber` call's
    /// result region joins `RegionInfo::fiber_result_regions` and is never a
    /// member of a region-rooted Owned subtree. A fiber acquires aliases by
    /// running (the scheduler's parent/child chain, `fiber/child`-style graph
    /// reads), so no structural obligation can bound its borrows
    /// (docs/impl/region/adopt.md). A NULLABLE fiber result (`fiber/child`
    /// before any resume) declares `Unknown` instead, or the type-dispatch prune
    /// would cut a live nil arm.
    Fiber,
    /// Returns its first argument (mutating pass-throughs).
    FirstArg,
}

/// Declarative definition of a primitive function.
///
/// All metadata for a primitive lives here. Each primitive module
/// exports a static array of these. Adding a new metadata field
/// means adding it here with a default; existing tables use
/// `..PrimitiveDef::DEFAULT`.
pub struct PrimitiveDef {
    /// The Elle-facing name (for example "math/sin", "pair").
    pub name: &'static str,
    /// The Rust implementation.
    pub func: PrimFn,
    /// Signal (errors, yields, etc.).
    pub signal: Signal,
    /// Argument count constraint.
    pub arity: Arity,
    /// One-line description for help/hover/docs.
    pub doc: &'static str,
    /// Parameter names for signature help.
    /// Empty slice for nullary or variadic-only functions.
    pub params: &'static [&'static str],
    /// Module/category (for example "math", "string", "file").
    /// Empty string for core (unprefixed) primitives.
    pub category: &'static str,
    /// Runnable example in Elle syntax. The documentation site shows it.
    /// Empty string if no example.
    pub example: &'static str,
    /// Aliases — additional names that resolve to the same function.
    /// Registered with identical metadata.
    pub aliases: &'static [&'static str],
    /// Declared region behavior. See [`RegionEffect`]. The region solver
    /// keys the opaque-call arg clique on this, and the declaration
    /// oracle (debug builds) checks the result side after every native
    /// call.
    pub effect: RegionEffect,
    /// The 0-based argument indices this primitive EMBEDS into its fresh result,
    /// meaningful only with [`RegionEffect::Fresh`]. The result's region holds a
    /// reference to each listed argument's region (as `%pair` embeds its
    /// car/cdr). So the region walk records `result ⊇ arg` in
    /// `RegionInfo::embed_edges` for each, the compile-time analog of the runtime
    /// alloc-scan (`find_object_cross_refs`) that counts the same embedding at
    /// allocation. The ownership forest counts the
    /// edge against external uniqueness and builds no subtree from it. Without it the
    /// forest cannot see a captured value flow OUT through an escaping result and
    /// would fold it into the capturing closure's Owned subtree
    /// (docs/impl/region/effects.md). Empty (the default) for a `Fresh` native that
    /// embeds none of its arguments (`popn`), which is exactly why `Fresh` alone
    /// cannot carry the fact. `with-traits` declares `&[1]` — its `traits` side-field
    /// embeds the arg-1 table into the cloned result — and `slice` and `string`
    /// declare `&[0]`, the source their view lies over.
    pub embeds: &'static [usize],
    /// The 0-based argument positions at which this native may take a moved
    /// value: a call offers the frame's own reference there, and the native
    /// takes it to detach the value's region in place (docs/impl/send/detach.md).
    /// The lowerer offers a move at a listed position only, and the dispatch
    /// hands the native only listed offers. Orthogonal to `effect`: a spawn
    /// takes its closure at 0 and stays `Fresh`, because a `Sends` claim would
    /// change the ownership forest. Empty (the default): the native takes
    /// nothing.
    pub takes: &'static [usize],
    /// Statically known return type, for type inference. See [`RetType`].
    pub ret: RetType,
    /// The native's heap result is an element MOVED OUT of a container argument
    /// (`%pop`/`pop` remove and return the last @array element), not shared with
    /// it (`first`/`get`) nor discarded (`del`/`remove`). A moved-out result needs
    /// the pass-through retain (the caller's owning reference). It must be taken
    /// BEFORE the container releases its own, or a sole-owned element's region is
    /// freed while the returned Value still points into it (the `raw-pop` probe
    /// in tests/impl/probe/store.lisp pins it). The native
    /// body performs that retain itself (`arena::pop_with_decref`), so
    /// `dispatch_native_call` must SKIP its own `pass_through_retain` — applying it
    /// again double-counts (a per-op leak). Orthogonal to `effect` (`%pop` is
    /// `PassThrough`, `pop` is `Funnel`): the retain-ordering fact is not a
    /// store/result-shape claim, so it rides its own flag. Empty/false (the
    /// default) for every non-removing native.
    pub moves_out: bool,
    /// Every heap result of this native already carries the caller's one owing
    /// reference, so `dispatch_native_call` must SKIP its pass-through retain.
    /// Applying it would hand the caller two references against one release,
    /// stranding the result's region graph per call. The `compile/*-module`
    /// test loaders declare it: their setup accumulator comes from running
    /// compiled code on the driving VM through `run_thunk_to_completion`. The
    /// value leaves that code through the return convention, and its return
    /// mint IS the caller's reference. A declarant must uphold the claim on every
    /// normally-completing path. `import/load-plugin` runs no thunk, so it takes
    /// an explicit `EscapeSite::NativeCallResult` retain in the body. The `moves_out`
    /// sibling states the same "body already supplied the reference" fact for
    /// container removal; this flag states it for thunk-run production
    /// (docs/impl/region/clique.md).
    /// Consumed only at dispatch — no solver site reads it (a thunk-run result
    /// is a call result like any other on the compile side). False (the
    /// default) for every native whose result the dispatch retain must fund.
    pub result_minted: bool,
    /// Capability bits this call requires that depend on its ARGUMENTS, not on
    /// the declaration in `signal`. Returns the extra bits to add to the
    /// capability gate's requirement for a given argument list.
    ///
    /// `io/submit` is the declarant: it spends whatever operation its request
    /// argument carries, so its requirement is that request's own
    /// [`crate::io::request::IoOp::required_bits`] — a spawn request makes the
    /// submit require `:exec`, a plain read requires only `:io`. This is the
    /// argument-dependent analogue of a `Signal`'s `propagates` mask for a
    /// closure parameter: a native whose authority is carried by a value rather
    /// than fixed by its name. `None` (the default) for every primitive whose
    /// requirement is exactly its declared `signal.bits`.
    pub bits_from_args: Option<fn(&[Value]) -> crate::value::fiber::SignalBits>,
    /// The native never runs Elle code: it calls no closure, resumes no fiber,
    /// and returns no signal the dispatch loop answers by running code. Type
    /// inference keeps a guard's fact across a call to it
    /// (docs/impl/typeinfer/facts.md). False (the default) for every native
    /// that may run Elle code, as one that dispatches on a trait does.
    pub runs_no_elle: bool,
    /// The native's signature in the vocabulary of signatures
    /// (docs/spec/signature.md), which `compile/primitives` reports. None (the
    /// default) for a native that declares none or declares by type.
    pub spec: Option<crate::primitives::spec::Spec>,
    /// One signature per type of the first argument, each for that type's
    /// default method (docs/spec/signature.md). Empty (the default) otherwise.
    pub by_type: &'static [(&'static str, crate::primitives::spec::Spec)],
}

impl PrimitiveDef {
    /// Default for struct-update syntax. Intentionally panics at
    /// runtime if `func` is called — forces explicit initialization.
    pub const DEFAULT: PrimitiveDef = PrimitiveDef {
        name: "",
        func: _default_prim,
        signal: Signal::silent(),
        arity: Arity::Exact(0),
        doc: "",
        params: &[],
        category: "",
        example: "",
        aliases: &[],
        effect: RegionEffect::Unknown,
        embeds: &[],
        takes: &[],
        ret: RetType::Unknown,
        moves_out: false,
        result_minted: false,
        bits_from_args: None,
        runs_no_elle: false,
        spec: None,
        by_type: &[],
    };

    /// Every spelling that resolves to this primitive: its name, then its
    /// aliases.
    pub fn names(&'static self) -> impl Iterator<Item = &'static str> {
        std::iter::once(self.name).chain(self.aliases.iter().copied())
    }
}

/// Placeholder function for DEFAULT — should never be called.
const fn _default_prim(
    _ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    _args: &[crate::value::Value],
) -> (crate::value::fiber::SignalBits, crate::value::Value) {
    panic!("PrimitiveDef::DEFAULT func called — this is a bug")
}

/// Declare primitive `PrimitiveDef`s. One entry is
/// `"elle-name" => rust_func { key: value, ... }`; only `name` and `func`
/// are required, every other field defaults to `PrimitiveDef::DEFAULT`.
///
/// Three forms:
///
/// - **Anonymous table** — emits `pub(crate) static PRIMITIVES: &[PrimitiveDef]`,
///   the per-module registration table:
///
///   ```ignore
///   primitive! {
///       "math/sqrt" => prim_sqrt {
///           signal: Signal::errors(), arity: Arity::Exact(1),
///           doc: "Square root.", params: &["x"],
///           category: "math", example: "(math/sqrt 16)",
///           aliases: &["sqrt"],
///       }
///       "and" => prim_and { arity: Arity::AtLeast(0), category: "logic" }
///   }
///   ```
///
/// - **Named table** — same, but a caller-chosen static name and visibility,
///   for the feature-gated side tables:
///
///   ```ignore
///   primitive!(pub(crate) static CALLBACK_PRIMITIVES =
///       "ffi/call" => prim_ffi_call { arity: Arity::AtLeast(2) }
///   );
///   ```
///
/// - **Single static** — one `static`, for the trait-method handles and the
///   ad-hoc no-op def. Requires an explicit type annotation so the arm
///   cannot be confused with a single-entry *table* (a bare
///   `static NAME = "x" => f { .. }` with one entry is always a table):
///
///   ```ignore
///   primitive!(static SEQ_FIRST: PrimitiveDef = "trait:Sequence:first" => trait_seq_first {
///       signal: Signal::errors(), arity: Arity::Exact(1), effect: RegionEffect::Funnel
///   });
///   ```
macro_rules! primitive {
    // Single static def. Forwards outer attributes (doc comments, `#[cfg]`).
    // The explicit `: Type` marks this as one def, not a single-entry table;
    // without it the named-table arm below wins and emits `&[PrimitiveDef]`.
    ( $(#[$meta:meta])* $vis:vis static $id:ident : $ty:ty = $name:literal => $func:ident { $( $key:ident : $val:expr ),* $(,)? } ) => {
        $(#[$meta])*
        #[allow(clippy::needless_update)]
        $vis static $id: $ty = crate::primitives::def::PrimitiveDef {
            name: $name,
            func: $func,
            $( $key : $val, )*
            ..crate::primitives::def::PrimitiveDef::DEFAULT
        };
    };

    // Named static table. Forwards outer attributes (doc comments, `#[cfg]`).
    ( $(#[$meta:meta])* $vis:vis static $tbl:ident = $( $name:literal => $func:ident { $( $key:ident : $val:expr ),* $(,)? } )* ) => {
        $(#[$meta])*
        $vis static $tbl: &[crate::primitives::def::PrimitiveDef] = &[
            $(
                #[allow(clippy::needless_update)]
                crate::primitives::def::PrimitiveDef {
                    name: $name,
                    func: $func,
                    $( $key : $val, )*
                    ..crate::primitives::def::PrimitiveDef::DEFAULT
                }
            ),*
        ];
    };

    // Anonymous `pub(crate) static PRIMITIVES` table.
    ( $( $name:literal => $func:ident { $( $key:ident : $val:expr ),* $(,)? } )* ) => {
        pub(crate) static PRIMITIVES: &[crate::primitives::def::PrimitiveDef] = &[
            $(
                #[allow(clippy::needless_update)]
                crate::primitives::def::PrimitiveDef {
                    name: $name,
                    func: $func,
                    $( $key : $val, )*
                    ..crate::primitives::def::PrimitiveDef::DEFAULT
                }
            ),*
        ];
    };
}

/// No-op primitive: returns (SIG_OK, nil). Used by ad-hoc Value::native_fn
/// creation in tests and FFI wrappers.
fn _noop_prim(
    _ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    _args: &[crate::value::Value],
) -> (crate::value::fiber::SignalBits, crate::value::Value) {
    (
        crate::value::fiber::SignalBits::EMPTY,
        crate::value::Value::NIL,
    )
}

primitive!(
    /// A silent, no-op PrimitiveDef for ad-hoc `Value::native_fn` creation.
    /// Used by tests and FFI wrappers that need a `&'static PrimitiveDef`.
    pub static NOOP_PRIM: PrimitiveDef = "<noop>" => _noop_prim {
        signal: Signal::silent(),
        arity: Arity::AtLeast(0),
    }
);
