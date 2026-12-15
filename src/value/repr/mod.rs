// audited: 2026-12-12
//! The 16-byte tagged-union `Value`: its tags, its immediate predicates, and its tag names.
//!
//! docs/impl/values.md
//!
//! Every value is exactly 16 bytes:
//!
//! ```text
//! tag:     u64 — type discriminant (the TAG_* constants in tag.rs)
//! payload: u64 — type-specific data:
//!                integers:  i64 reinterpreted as u64
//!                floats:    f64::to_bits()
//!                symbols:   u64 FNV-1a hash of the name
//!                keywords:  u64 FNV-1a hash of the name
//!                native fn: u32 prim_id
//!                cpointer:  usize address
//!                inline string: up to 8 bytes, the rest zero
//!                heap:      *const () pointer to HeapObject
//! ```

mod accessors;
pub(crate) use accessors::tag_type_name;
#[cfg(test)]
pub(crate) use accessors::type_names;
mod constructors;
pub(crate) mod eq;
pub(crate) mod tag;
pub use tag::*;
mod scalar;
mod traits;

#[cfg(test)]
mod tests;

// =============================================================================
// Value Struct
// =============================================================================

/// Core value type using a 16-byte tagged union.
///
/// This is exactly 16 bytes and implements Copy.
///
/// `tag` is one of the TAG_* constants, and only this module reads it.
/// `payload` interpretation depends on `tag` — see module-level docs.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Value {
    pub(in crate::value::repr) tag: u64,
    pub(crate) payload: u64,
}

// Compile-time size assertion
const _: () = assert!(std::mem::size_of::<Value>() == 16);

impl Value {
    /// Representation identity: the same 16 bytes, so for a heap value the same
    /// object — never structural equality (`PartialEq` compares immutable heap
    /// contents, so two distinct allocations can be `==` while living in
    /// different regions). Use this where a match stands for "the very value
    /// recorded earlier", for example the delivery ledger's records
    /// (`Fiber::delivery`).
    #[inline]
    pub(crate) fn bit_identical(self, other: Value) -> bool {
        self.tag == other.tag && self.payload == other.payload
    }

    // =========================================================================
    // Constants
    // =========================================================================

    pub const NIL: Value = Value {
        tag: TAG_NIL,
        payload: 0,
    };
    pub const TRUE: Value = Value {
        tag: TAG_TRUE,
        payload: 0,
    };
    pub const FALSE: Value = Value {
        tag: TAG_FALSE,
        payload: 0,
    };
    pub const EMPTY_LIST: Value = Value {
        tag: TAG_EMPTY_LIST,
        payload: 0,
    };
    pub const UNDEFINED: Value = Value {
        tag: TAG_UNDEFINED,
        payload: 0,
    };

    // =========================================================================
    // Type Predicates (non-heap immediates)
    // =========================================================================

    /// Check if this is the nil value.
    #[inline]
    pub fn is_nil(&self) -> bool {
        self.tag == TAG_NIL
    }

    /// Check if this is an empty list.
    #[inline]
    pub fn is_empty_list(&self) -> bool {
        self.tag == TAG_EMPTY_LIST
    }

    /// Check if this is the undefined sentinel value.
    #[inline]
    pub fn is_undefined(&self) -> bool {
        self.tag == TAG_UNDEFINED
    }

    /// Check if this is a boolean (true or false).
    #[inline]
    pub fn is_bool(&self) -> bool {
        self.tag == TAG_TRUE || self.tag == TAG_FALSE
    }

    /// Check if this is an integer.
    #[inline]
    pub fn is_int(&self) -> bool {
        self.tag == TAG_INT
    }

    /// Check if this is a float.
    #[inline]
    pub fn is_float(&self) -> bool {
        self.tag == TAG_FLOAT
    }

    /// Check if this is a number (int or float).
    #[inline]
    pub fn is_number(&self) -> bool {
        self.is_int() || self.is_float()
    }

    /// Check if this is a symbol.
    #[inline]
    pub fn is_symbol(&self) -> bool {
        self.tag == TAG_SYMBOL
    }

    /// Check if this is a keyword.
    #[inline]
    pub fn is_keyword(&self) -> bool {
        self.tag == TAG_KEYWORD
    }

    /// Check if this is a raw C pointer.
    #[inline]
    pub fn is_pointer(&self) -> bool {
        self.tag == TAG_CPOINTER
    }

    /// Check if this is a heap pointer.
    #[inline]
    pub fn is_heap(&self) -> bool {
        self.tag & TAG_HEAP != 0
    }

    /// Check if this value is truthy (everything except nil and false).
    /// A debug build asserts that UNDEFINED never reaches this check.
    #[inline]
    pub fn is_truthy(&self) -> bool {
        debug_assert!(
            !self.is_undefined(),
            "UNDEFINED leaked into truthiness check"
        );
        self.tag != TAG_NIL && self.tag != TAG_FALSE
    }

    /// The reason these bits cannot be a live `Value`, or `None` when they can.
    ///
    /// A conservative structural check for the park/resume tripwires
    /// (`elle_jit_yield`, `resume_suspended`). The tag must be one of the
    /// `TAG_*` constants or an inline string's, each of which `tag_name`
    /// names. A heap tag must carry
    /// an 8-byte-aligned payload above the first page, where no mapping ever
    /// lands. A permutation of valid values passes. The check catches torn or
    /// zeroed slots, and a slot a freed page's recycled bytes spell, not
    /// misplaced ones.
    pub fn malformed_reason(&self) -> Option<&'static str> {
        if Self::known_tag_name(self.tag).is_none() {
            return Some("no TAG_ constant names the tag");
        }
        if self.is_heap() {
            if self.payload == 0 {
                return Some("heap tag with null payload");
            }
            if self.payload < 4096 {
                return Some("heap tag with payload below the first page");
            }
            if !self.payload.is_multiple_of(8) {
                return Some("heap tag with unaligned payload");
            }
        }
        None
    }

    /// The static name of this value's TAG — no heap dereference. A parked
    /// frame may carry values in slots that are past their last use
    /// (uncounted borrows whose regions are already freed), so a trace over
    /// a whole frame must never deref; `type_name` would.
    pub fn tag_name(&self) -> &'static str {
        Self::known_tag_name(self.tag).unwrap_or("invalid")
    }

    /// The name of the `TAG_*` constant `tag` is, or `None` when it is none of
    /// them. Both [`Value::tag_name`] and [`Value::malformed_reason`] read it,
    /// so a tag the trace calls invalid is a tag the tripwires refuse.
    fn known_tag_name(tag: u64) -> Option<&'static str> {
        if let Some(len) = inline_len(tag) {
            return (len <= INLINE_MAX).then_some("string");
        }
        Some(match tag {
            TAG_INT => "int",
            TAG_FLOAT => "float",
            TAG_NIL => "nil",
            TAG_TRUE | TAG_FALSE => "bool",
            TAG_EMPTY_LIST => "empty",
            TAG_SYMBOL => "sym",
            TAG_KEYWORD => "kw",
            TAG_UNDEFINED => "undef",
            TAG_CPOINTER => "cptr",
            TAG_NATIVE_FN => "native",
            TAG_STRING_MUT => "@string",
            TAG_ARRAY => "array",
            TAG_ARRAY_MUT => "@array",
            TAG_STRUCT => "struct",
            TAG_STRUCT_MUT => "@struct",
            TAG_CONS => "cons",
            TAG_CLOSURE => "closure",
            TAG_BYTES => "bytes",
            TAG_BYTES_MUT => "@bytes",
            TAG_SET => "set",
            TAG_SET_MUT => "@set",
            TAG_LBOX => "lbox",
            TAG_FIBER => "fiber",
            TAG_SYNTAX => "syntax",
            TAG_STRING => "string",
            TAG_FFI_SIG => "ffi-sig",
            TAG_FFI_TYPE => "ffi-type",
            TAG_LIB_HANDLE => "lib",
            TAG_MANAGED_PTR => "managed",
            TAG_EXTERNAL => "external",
            TAG_PARAMETER => "param",
            TAG_THREAD => "thread",
            TAG_CAPTURE_CELL => "cell",
            TAG_CLOSURE_TEMPLATE => "template",
            TAG_MACRO => "macro",
            _ => return None,
        })
    }

    /// Render `values` as a comma-joined tag-name list for trace output
    /// (`--trace=park`). Tag names only — never dereferences (see
    /// [`Value::tag_name`]); raw bits are shown for a malformed value.
    pub fn type_name_line(values: &[Value]) -> String {
        values
            .iter()
            .map(|v| {
                if v.malformed_reason().is_some() {
                    format!("bad(0x{:x},0x{:x})", v.tag, v.payload)
                } else {
                    v.tag_name().to_string()
                }
            })
            .collect::<Vec<_>>()
            .join(",")
    }

    /// Create a heap pointer value from a raw pointer and an explicit tag.
    ///
    /// # Safety
    /// The pointer must be valid, properly aligned, and point to a HeapObject
    /// of the type indicated by `tag`. The caller is responsible for ensuring
    /// the pointed-to memory remains valid.
    #[inline]
    pub fn from_heap_ptr(ptr: *const (), tag: u64) -> Self {
        Value {
            tag,
            payload: ptr as u64,
        }
    }
}
