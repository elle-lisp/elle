// audited: 2026-12-24
//! The ergonomic `ctx.*` allocation surface: one constructor per heap type,
//! each born on the ctx's heap in the ctx's own region.
//! docs/impl/region/ctx.md

use super::Alloc;
use crate::value::heap::HeapObject;
use crate::value::Value;

/// Generate the ergonomic `ctx.*` constructors, one spec line per heap type.
/// Each forwards to the matching `value::build::*` source with the ctx's own
/// heap and region, so a native body reads `ctx.string("x")`.
macro_rules! ctx_ctors {
    ( $(
        $(#[$attr:meta])*
        $name:ident ( $($arg:ident : $ty:ty),* $(,)? ) ;
    )* ) => {
        impl<'h> Alloc<'h> {
            $(
                $(#[$attr])*
                #[inline]
                // `&self`, not `&mut self`: `self.heap()` reborrows the ctx's
                // raw heap pointer for exactly this allocation, so nested
                // constructor calls (`ctx.pair(ctx.string(a), b)`) borrow-check —
                // the inner reborrow drops before the outer one is taken.
                pub fn $name(&self $(, $arg: $ty)*) -> Value {
                    crate::value::build::$name(self.heap() $(, $arg)*, self.region)
                }
            )*
        }
    };
}

ctx_ctors! {
    /// Allocate a string into the call's region.
    string (s: impl AsRef<str>);
    /// Allocate a cons cell into the call's region.
    pair (head: Value, tail: Value);
    /// Allocate an immutable array into the call's region.
    array (elements: impl AsRef<[Value]>);
    /// Allocate a mutable `@array` into the call's region.
    array_mut (elements: impl AsRef<[Value]>);
    /// Allocate a mutable `@array` carrying `traits` into the call's region.
    array_mut_with_traits (elements: &[Value], traits: Value);
    /// Allocate an empty mutable `@struct` into the call's region.
    struct_mut ();
    /// Allocate a mutable `@struct` with entries into the call's region.
    struct_mut_from (
        entries: std::collections::BTreeMap<crate::value::heap::TableKey, Value>
    );
    /// Allocate a mutable `@struct` carrying `traits` into the call's region,
    /// from entries whose keys ascend and are distinct.
    struct_mut_with_traits (entries: &[(crate::value::heap::TableKey, Value)], traits: Value);
    /// Allocate an immutable struct (from an unsorted map) into the call's region.
    struct_from (
        fields: std::collections::BTreeMap<crate::value::heap::TableKey, Value>
    );
    /// Allocate an immutable struct (from pre-sorted entries) into the call's region.
    struct_from_sorted (
        entries: Vec<(crate::value::heap::TableKey, Value)>
    );
    /// Allocate a closure into the call's region.
    closure (c: crate::value::heap::Closure);
    /// Allocate a header over a code object's payload into the call's region.
    template (code: &crate::value::ClosureTemplate);
    /// Allocate a user box (`LBox`) into the call's region.
    lbox (value: Value);
    /// Allocate a compiler capture cell into the call's region.
    capture_cell (value: Value, origin: crate::value::heap::CellOrigin);
    /// Allocate a mutable `@string` into the call's region. It takes text, so
    /// an `@string` holds valid UTF-8 from the moment it exists.
    string_mut (text: String);
    /// Allocate a mutable `@string` carrying `traits` into the call's region.
    string_mut_with_traits (text: &str, traits: Value);
    /// Allocate immutable bytes into the call's region.
    bytes (data: Vec<u8>);
    /// Allocate `len` zero bytes into the call's region, with no Rust buffer
    /// built first.
    zeroed_bytes (len: usize);
    /// Allocate the concatenation of `parts` as bytes into the call's region.
    joined_bytes (parts: &[&[u8]]);
    /// A bytes header in the call's region over `backing`, with no copy: a
    /// view (docs/impl/values.md). `backing` must be the payload of a string
    /// or bytes resident in a region of this heap.
    bytes_view (backing: &[u8]);
    /// A string header in the call's region over `backing`, a view as
    /// `bytes_view` is, for a caller that has just read all of it.
    string_view (backing: &str);
    /// A `string_view` over text cut from another string between graphemes,
    /// which holds `count` of them, when that is known.
    string_cut (backing: &str, count: Option<usize>);
    /// Allocate mutable `@bytes` into the call's region.
    bytes_mut (data: Vec<u8>);
    /// Allocate mutable `@bytes` carrying `traits` into the call's region.
    bytes_mut_with_traits (data: &[u8], traits: Value);
    /// Allocate a syntax object into the call's region.
    syntax (s: crate::syntax::Syntax);
    /// Allocate a syntax object over a node whose tree already lives in the
    /// call's region, with no copy.
    syntax_resident (s: crate::syntax::Syntax);
    /// Allocate an immutable set into the call's region.
    set (items: std::collections::BTreeSet<Value>);
    /// Allocate a mutable set into the call's region.
    set_mut (items: std::collections::BTreeSet<Value>);
    /// Allocate a mutable set carrying `traits` into the call's region, from
    /// ascending, distinct members.
    set_mut_with_traits (members: &[Value], traits: Value);
    /// Allocate a managed FFI pointer into the call's region (NULL ⇒ nil).
    managed_pointer (addr: usize);
}

impl<'h> Alloc<'h> {
    /// Allocate an opaque external (plugin-provided) object into the call's
    /// region. Hand-written rather than macro-generated because of the generic
    /// `T`.
    #[inline]
    pub fn external<T: std::any::Any + 'static>(&self, type_name: &'static str, data: T) -> Value {
        crate::value::build::external(self.heap(), type_name, data, self.region)
    }

    /// Build a proper list (cons chain) into the call's region — every cell on
    /// the ctx's own heap. Hand-written rather than macro-generated because of
    /// the generic `IntoIterator`.
    #[inline]
    pub fn list(&self, values: impl IntoIterator<Item = Value>) -> Value {
        crate::value::build::list(self.heap(), values, self.region)
    }

    // ── Single-object ctors with no `value::build::*` twin ──────────────
    //
    // These wrap one `HeapObject` (no `RegionSlice` payload), so they allocate
    // directly into the call's region via `alloc`. Hand-written because their
    // arg shapes / construction logic are specific (a minted id, a handle
    // wrapper, an FFI descriptor).

    /// Allocate a dynamic `parameter` with `default` into the call's region.
    #[inline]
    pub fn parameter(&self, default: Value) -> Value {
        self.alloc(HeapObject::Parameter {
            id: crate::value::parameter::mint(),
            default,
            traits: Value::NIL,
        })
    }

    /// Allocate a `fiber` into the call's region.
    #[inline]
    pub fn fiber(&self, f: crate::value::fiber::Fiber) -> Value {
        use crate::value::fiber::FiberHandle;
        self.alloc(HeapObject::Fiber {
            handle: FiberHandle::new(f),
            traits: Value::NIL,
        })
    }

    /// Allocate a `fiber` from an existing handle into the call's region.
    #[inline]
    pub fn fiber_from_handle(&self, handle: crate::value::fiber::FiberHandle) -> Value {
        self.alloc(HeapObject::Fiber {
            handle,
            traits: Value::NIL,
        })
    }

    /// Allocate an FFI compound type descriptor into the call's region.
    #[inline]
    pub fn ffi_type(&self, desc: crate::ffi::types::TypeDesc) -> Value {
        self.alloc(HeapObject::FFIType(desc))
    }

    /// Allocate an FFI signature into the call's region.
    #[inline]
    pub fn ffi_signature(&self, sig: crate::ffi::types::Signature) -> Value {
        use crate::value::heap::CifCache;
        #[cfg(feature = "ffi")]
        let cache: CifCache = std::cell::RefCell::new(None);
        #[cfg(not(feature = "ffi"))]
        let cache: CifCache = ();
        self.alloc(HeapObject::FFISignature(sig, cache))
    }

    /// Allocate a library handle into the call's region.
    #[inline]
    pub fn lib_handle(&self, id: u32) -> Value {
        self.alloc(HeapObject::LibHandle(id))
    }

    /// Allocate a thread handle into the call's region, with an empty box
    /// beside it for the joined result (docs/impl/send/spawn.md).
    /// `handle` takes the box and answers the handle that holds it.
    #[inline]
    pub(crate) fn thread_handle(
        &self,
        handle: impl FnOnce(Value) -> crate::value::heap::ThreadHandle,
    ) -> Value {
        self.alloc(HeapObject::ThreadHandle {
            handle: handle(self.lbox(Value::NIL)),
            traits: Value::NIL,
        })
    }
}
