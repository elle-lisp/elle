// audited: 2026-12-29
//! Value accessors for extracting typed data from Values.
//!
//! docs/impl/values.md

use std::any::Any;

use super::{
    Value, TAG_ARRAY, TAG_ARRAY_MUT, TAG_BYTES, TAG_BYTES_MUT, TAG_CAPTURE_CELL, TAG_CLOSURE,
    TAG_CONS, TAG_EXTERNAL, TAG_FALSE, TAG_FFI_SIG, TAG_FFI_TYPE, TAG_FIBER, TAG_LBOX,
    TAG_LIB_HANDLE, TAG_MACRO, TAG_MANAGED_PTR, TAG_NATIVE_FN, TAG_PARAMETER, TAG_SET, TAG_SET_MUT,
    TAG_STRING, TAG_STRING_INLINE, TAG_STRING_MUT, TAG_STRUCT, TAG_STRUCT_MUT, TAG_SYNTAX,
    TAG_THREAD, TAG_TRUE,
};
// The bits only the string predicate reads.
use super::{TAG_HEAP, TAG_LEN_MASK};

mod predicates;

mod conversions;

mod stores;

mod typename;
pub(crate) use typename::tag_type_name;
#[cfg(test)]
pub(crate) use typename::type_names;

impl Value {
    // =========================================================================
    // Immediate Value Extractors
    // =========================================================================

    /// Extract the keyword hash. Returns None if not a keyword.
    /// Fast path — no lock acquisition, no allocation.
    #[inline]
    pub fn keyword_hash(&self) -> Option<u64> {
        if self.is_keyword() {
            Some(self.payload)
        } else {
            None
        }
    }

    // =========================================================================
    // Heap Type Predicates
    // =========================================================================

    /// Get the heap tag if this is a heap value.
    #[inline]
    pub fn heap_tag(&self) -> Option<crate::value::heap::HeapTag> {
        use crate::value::heap::deref;
        if self.is_heap() {
            Some(unsafe { deref(*self).tag() })
        } else {
            None
        }
    }

    // =========================================================================
    // Heap Value Extractors
    // =========================================================================

    /// The bytes of an inline string, borrowed from this value's own payload,
    /// so the borrow lives no longer than the value it reads.
    #[inline]
    pub(in crate::value::repr) fn inline_bytes(&self) -> Option<&[u8]> {
        let len = super::inline_len(self.tag)?.min(super::INLINE_MAX);
        // SAFETY: the payload is eight bytes inside `self`, and `len` is at
        // most eight.
        Some(unsafe { std::slice::from_raw_parts(&self.payload as *const u64 as *const u8, len) })
    }

    /// The contents of an immutable string: borrowed from this value for an
    /// inline string, and from its region pages for a heap string. `None` for
    /// every other value, `@string` included: a mutable store is read through a
    /// guard ([`Value::string_mut_read`]).
    #[inline]
    pub fn as_str(&self) -> Option<&str> {
        use crate::value::heap::{deref, HeapObject};
        if let Some(bytes) = self.inline_bytes() {
            // SAFETY: an inline string is built from a `&str` alone
            // (`Value::inline_string`), so its bytes are UTF-8.
            return Some(unsafe { std::str::from_utf8_unchecked(bytes) });
        }
        if !self.is_heap() {
            return None;
        }
        match unsafe { deref(*self) } {
            HeapObject::LString { s, .. } => {
                // SAFETY: LString's bytes are always valid UTF-8 (enforced by
                // constructors). The arena outlives the borrow.
                Some(unsafe { std::str::from_utf8_unchecked(s.as_slice()) })
            }
            _ => None,
        }
    }

    /// Access string contents via closure. Works for heap strings.
    /// Returns None if this is not a string.
    #[inline]
    pub fn with_string<R>(&self, f: impl FnOnce(&str) -> R) -> Option<R> {
        self.as_str().map(f)
    }

    /// Read the text of a string or an `@string` through `f`. `None` for every
    /// other value. An `@string` stays borrowed until `f` returns, so `f` must
    /// not write to it. The read costs nothing per byte: an `@string` is built
    /// from text and written only through `string_splice`, which keeps it UTF-8.
    pub fn with_text<R>(&self, f: impl FnOnce(&str) -> R) -> Option<R> {
        if let Some(text) = self.as_str() {
            return Some(f(text));
        }
        let bytes = self.string_mut_read()?;
        // SAFETY: every @string is built from text (`build::string_mut`) and
        // written only through `arena::string_splice`, which splices text at
        // code point boundaries, so its bytes are valid UTF-8. A check here
        // would read the whole store on every call, and a walk calls once per
        // grapheme (tests/impl/string-walk-linear.lisp).
        Some(f(unsafe { std::str::from_utf8_unchecked(&bytes) }))
    }

    /// Compare two string values lexicographically.
    /// Returns None if either value is not a string.
    pub fn compare_str(&self, other: &Value) -> Option<std::cmp::Ordering> {
        self.with_string(|sa| other.with_string(|sb| sa.cmp(sb)))
            .flatten()
    }

    /// Compare two keyword values by hash — the portable order sorted
    /// containers rely on, deterministic in every instance and build.
    /// Returns None if either value is not a keyword.
    pub fn compare_keyword(&self, other: &Value) -> Option<std::cmp::Ordering> {
        match (self.keyword_hash(), other.keyword_hash()) {
            (Some(a), Some(b)) => Some(a.cmp(&b)),
            _ => None,
        }
    }

    /// Get or prepare the cached CIF for an FFI signature.
    /// Returns None if this is not an FFI signature.
    ///
    /// The CIF is lazily prepared on first access and cached for reuse.
    #[cfg(feature = "ffi")]
    pub fn get_or_prepare_cif(&self) -> Option<std::cell::Ref<'_, libffi::middle::Cif>> {
        use crate::value::heap::{deref, HeapObject};
        if !self.is_ffi_sig() {
            return None;
        }
        match unsafe { deref(*self) } {
            HeapObject::FFISignature(sig, cif_cache) => {
                // Write only on the first use: a callback may call through the
                // signature an outer `ffi/call` still borrows.
                if cif_cache.borrow().is_none() {
                    let cif = crate::ffi::call::prepare_cif(sig);
                    *cif_cache.borrow_mut() = Some(Box::new(cif));
                }
                // Return a Ref to the cached CIF
                Some(std::cell::Ref::map(cif_cache.borrow(), |opt| {
                    opt.as_deref().unwrap()
                }))
            }
            _ => None,
        }
    }

    /// Try to extract an external object's data as a specific Rust type.
    pub fn as_external<T: Any + 'static>(&self) -> Option<&T> {
        use crate::value::heap::{deref, HeapObject};
        if !self.is_external() {
            return None;
        }
        unsafe {
            match deref(*self) {
                HeapObject::External { obj, .. } => obj.data.downcast_ref::<T>(),
                _ => None,
            }
        }
    }

    /// Get the type name of an external object, if this value is one.
    pub fn external_type_name(&self) -> Option<&'static str> {
        use crate::value::heap::{deref, HeapObject};
        if !self.is_external() {
            return None;
        }
        unsafe {
            match deref(*self) {
                HeapObject::External { obj, .. } => Some(obj.type_name),
                _ => None,
            }
        }
    }

    /// Convert a proper cons-list to a `Vec`. Plain lists only: a syntax-wrapped
    /// list allocates fresh syntax wrappers, so it needs [`Self::list_to_vec_in`], which
    /// takes the heap. A syntax object here is reported as an improper list.
    pub fn list_to_vec(&self) -> Result<Vec<Value>, &'static str> {
        let mut items = Vec::new();
        self.list_into(&mut items).map(|()| items)
    }

    /// Append a proper cons-list's items to `out`, as [`Self::list_to_vec`]
    /// reads them. Copies into a buffer the caller keeps, so a warm buffer
    /// allocates nothing (docs/impl/spares.md). On an improper list, `out`
    /// holds the items before the break.
    pub fn list_into(&self, out: &mut Vec<Value>) -> Result<(), &'static str> {
        if self.as_syntax().is_some() {
            return Err("Not a proper list");
        }
        self.cons_list_into(out)
    }

    /// Convert a proper list to a `Vec`, unwrapping a syntax-wrapped list into
    /// `Value::syntax` items born in one fresh region on `heap`. The explicit heap
    /// is the allocation this performs made visible in the signature (the honesty
    /// invariant); a plain cons-list behaves exactly like [`Self::list_to_vec`].
    pub fn list_to_vec_in(
        &self,
        heap: &mut crate::value::fiberheap::FiberHeap,
    ) -> Result<Vec<Value>, &'static str> {
        if let Some(syntax) = self.as_syntax() {
            if let crate::syntax::SyntaxKind::List(items) = &syntax.kind {
                let region = heap.new_runtime_region();
                return Ok(items
                    .iter()
                    .map(|item| crate::value::build::syntax(&mut *heap, *item, region))
                    .collect());
            }
            return Err("Not a proper list");
        }
        let mut items = Vec::new();
        self.cons_list_into(&mut items).map(|()| items)
    }

    /// The cons-list walk shared by `list_into` and `list_to_vec_in`, pushing
    /// each item onto `out`. Handles a syntax-wrapped `nil`/empty list reached
    /// as a list tail (for example from `letrec` in macros).
    fn cons_list_into(&self, out: &mut Vec<Value>) -> Result<(), &'static str> {
        let mut current = *self;
        loop {
            if current.is_nil() || current.is_empty_list() {
                return Ok(());
            }
            if let Some(syntax) = current.as_syntax() {
                match &syntax.kind {
                    crate::syntax::SyntaxKind::Nil => return Ok(()),
                    crate::syntax::SyntaxKind::List(items) if items.is_empty() => return Ok(()),
                    _ => {}
                }
            }
            if let Some(pair) = current.as_pair() {
                out.push(pair.first);
                current = pair.rest;
            } else {
                return Err("Not a proper list");
            }
        }
    }
}
