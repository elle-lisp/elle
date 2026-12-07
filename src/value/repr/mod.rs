// audited: 2026-12-07
//! The 16-byte tagged-union `Value`: its tags, its immediate predicates, and its scalar serde.
//!
//! docs/impl/values.md
//!
//! Every value is exactly 16 bytes:
//!
//! ```text
//! tag:     u64 — type discriminant (TAG_* constants below)
//! payload: u64 — type-specific data:
//!                integers:  i64 reinterpreted as u64
//!                floats:    f64::to_bits()
//!                symbols:   u64 FNV-1a hash of the name
//!                keywords:  u64 FNV-1a hash of the name
//!                native fn: u32 prim_id
//!                cpointer:  usize address
//!                heap:      *const () pointer to HeapObject
//! ```

mod accessors;
pub(crate) use accessors::tag_type_name;
mod constructors;
pub(crate) mod eq;
pub(crate) mod tag;
mod traits;

#[cfg(test)]
mod tests;

// =============================================================================
// Tag Constants
// =============================================================================

pub const TAG_INT: u64 = 0;
pub const TAG_FLOAT: u64 = 1;
pub const TAG_NIL: u64 = 2;
pub const TAG_TRUE: u64 = 3;
pub const TAG_FALSE: u64 = 4;
pub const TAG_EMPTY_LIST: u64 = 5;
pub const TAG_SYMBOL: u64 = 6;
pub const TAG_KEYWORD: u64 = 7;
pub const TAG_UNDEFINED: u64 = 8;
pub const TAG_CPOINTER: u64 = 9;

// Native-fns are immediate: the tag sits below TAG_HEAP_START, and the payload
// is a prim_id that `primitives::prim_def` resolves. Every use names a tag by
// its constant, never by its number.
pub const TAG_NATIVE_FN: u64 = 10;

// Heap types (tag >= TAG_HEAP_START means is_heap() is true)
pub const TAG_HEAP_START: u64 = 11;
pub const TAG_STRING: u64 = 26;
pub const TAG_STRING_MUT: u64 = 11;
pub const TAG_ARRAY: u64 = 12;
pub const TAG_ARRAY_MUT: u64 = 13;
pub const TAG_STRUCT: u64 = 14;
pub const TAG_STRUCT_MUT: u64 = 15;
pub const TAG_CONS: u64 = 16;
pub const TAG_CLOSURE: u64 = 17;
pub const TAG_BYTES: u64 = 18;
pub const TAG_BYTES_MUT: u64 = 19;
pub const TAG_SET: u64 = 20;
pub const TAG_SET_MUT: u64 = 21;
pub const TAG_LBOX: u64 = 22;
pub const TAG_CAPTURE_CELL: u64 = 34;
pub const TAG_FIBER: u64 = 23;
pub const TAG_SYNTAX: u64 = 24;
pub const TAG_FFI_SIG: u64 = 27;
pub const TAG_FFI_TYPE: u64 = 28;
pub const TAG_LIB_HANDLE: u64 = 29;
pub const TAG_MANAGED_PTR: u64 = 30;
pub const TAG_EXTERNAL: u64 = 31;
pub const TAG_PARAMETER: u64 = 32;
pub const TAG_THREAD: u64 = 33;
// Region-allocated closure template (HeapObject::ClosureTemplate). Never a
// user-visible value; tag distinct from TAG_CLOSURE so the arena's tag/object
// agreement check (UAF oracle) still fires on a template/instance confusion.
pub const TAG_CLOSURE_TEMPLATE: u64 = 35;
pub const TAG_MACRO: u64 = 36;
/// The largest tag. A tag past it is malformed, and a table indexed by tag
/// takes one entry more.
pub const TAG_LAST: u64 = TAG_MACRO;

// =============================================================================
// Value Struct
// =============================================================================

/// Core value type using a 16-byte tagged union.
///
/// This is exactly 16 bytes and implements Copy.
///
/// `tag` is one of the TAG_* constants above.
/// `payload` interpretation depends on `tag` — see module-level docs.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Value {
    pub(crate) tag: u64,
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
        self.tag >= TAG_HEAP_START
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
    /// `TAG_*` constants, each of which `tag_name` names. A heap tag must carry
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

// =============================================================================
// Scalar serialization (body fragments)
// =============================================================================
//
// HIR derives serde so a body fragment can be encoded (docs/impl/graft.md),
// and a node that holds a datum holds a `Value`. Only a scalar crosses: int,
// float, bool, nil, the empty list, symbol, keyword, and a native-fn
// immediate. A symbol and a keyword carry their name's hash, which is the same
// in every process. A prim id is valid against the primitive tables of the
// build that wrote it, and a boot image, which carries fragments to another
// process, keys on that build. Every malformed input must come back as a serde
// error, never a panic: a fragment that does not decode is a body the payload
// does not carry. `ScalarPayload`'s single derived enum tag makes an
// out-of-range discriminant a native bincode error.
impl serde::Serialize for Value {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::Error;
        if self.is_heap() {
            return Err(Error::custom("cannot serialize heap Value"));
        }
        let payload = if let Some(id) = self.as_symbol() {
            ScalarPayload::Symbol(id.0)
        } else if let Some(hash) = self.keyword_hash() {
            ScalarPayload::Keyword(hash)
        } else if let Some(b) = self.as_bool() {
            ScalarPayload::Bool(b)
        } else if self.is_native_fn() {
            // A native-fn payload is a prim_id, which names one def in every
            // process of one build.
            ScalarPayload::NativeFn(self.payload as u32)
        } else if self.is_nil() {
            ScalarPayload::Nil
        } else if self.is_empty_list() {
            ScalarPayload::EmptyList
        } else if let Some(n) = self.as_int() {
            ScalarPayload::Int(n)
        } else if let Some(f) = self.as_float() {
            ScalarPayload::Float(f)
        } else {
            return Err(Error::custom("unsupported scalar Value"));
        };
        payload.serialize(s)
    }
}

impl<'de> serde::Deserialize<'de> for Value {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match ScalarPayload::deserialize(d)? {
            ScalarPayload::Nil => Value::NIL,
            ScalarPayload::EmptyList => Value::EMPTY_LIST,
            ScalarPayload::Bool(b) => Value::bool(b),
            ScalarPayload::Int(n) => Value::int(n),
            ScalarPayload::Float(f) => Value::float(f),
            ScalarPayload::Symbol(hash) => Value::symbol(crate::value::SymbolId(hash)),
            ScalarPayload::Keyword(hash) => Value::keyword_from_hash(hash),
            ScalarPayload::NativeFn(id) => match crate::primitives::prim_def(id) {
                Some(def) => Value::native_fn(def),
                // Bytes a build with other primitive tables wrote are no
                // body, not a reason to crash.
                None => return Err(serde::de::Error::custom(format!("unknown prim id {id}"))),
            },
        })
    }
}

/// The single wire form of a scalar `Value`. Its derived enum tag is the only
/// discriminant — both serde directions share it, so the encoding cannot
/// drift and an invalid tag is a bincode error, not a panic.
#[derive(serde::Serialize, serde::Deserialize)]
enum ScalarPayload {
    Nil,
    EmptyList,
    Bool(bool),
    Int(i64),
    Float(f64),
    Symbol(u64),
    Keyword(u64),
    NativeFn(u32),
}
