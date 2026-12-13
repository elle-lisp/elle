// audited: 2026-12-12
//! A tag's encoding: the constants, the compares emitted code makes, each heap object's tag, and a value's two words.
//!
//! docs/impl/values.md
//!
//! A tag that encodes heap residence or mutability is private to the repr
//! module. Code elsewhere asks a predicate, a [`TagTest`] or
//! [`heap_value_tag`], so a change to that encoding stays in this module.

use super::Value;
use crate::value::heap::HeapTag;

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
// is a prim_id that `primitives::prim_def` resolves.
pub const TAG_NATIVE_FN: u64 = 10;

/// The bit that makes a kind's tag the tag of its mutable twin. Only a string,
/// array, struct, bytes or set kind takes it.
pub(in crate::value::repr) const TAG_MUTABLE: u64 = 1 << 9;

/// The bit that says a value's payload points at a heap object.
#[allow(dead_code)]
pub(in crate::value::repr) const TAG_HEAP: u64 = 1 << 8;
/// Where an inline string's length, in bytes, sits in its tag.
#[allow(dead_code)]
pub(in crate::value::repr) const TAG_LEN_SHIFT: u64 = 10;
/// The tag of the empty inline string: the string kind with no heap bit.
#[allow(dead_code)]
pub(in crate::value::repr) const TAG_STRING_INLINE: u64 = 26;
/// The most bytes an inline string holds.
#[allow(dead_code)]
pub(crate) const INLINE_MAX: usize = 8;

/// The first heap kind: `Value::is_heap` answers `tag >= TAG_HEAP_START`.
pub(in crate::value::repr) const TAG_HEAP_START: u64 = 12;
pub(in crate::value::repr) const TAG_STRING: u64 = 26;
pub(in crate::value::repr) const TAG_STRING_MUT: u64 = TAG_STRING | TAG_MUTABLE;
pub(in crate::value::repr) const TAG_ARRAY: u64 = 12;
pub(in crate::value::repr) const TAG_ARRAY_MUT: u64 = TAG_ARRAY | TAG_MUTABLE;
pub(in crate::value::repr) const TAG_STRUCT: u64 = 14;
pub(in crate::value::repr) const TAG_STRUCT_MUT: u64 = TAG_STRUCT | TAG_MUTABLE;
pub const TAG_CONS: u64 = 16;
pub const TAG_CLOSURE: u64 = 17;
pub(in crate::value::repr) const TAG_BYTES: u64 = 18;
pub(in crate::value::repr) const TAG_BYTES_MUT: u64 = TAG_BYTES | TAG_MUTABLE;
pub(in crate::value::repr) const TAG_SET: u64 = 20;
pub(in crate::value::repr) const TAG_SET_MUT: u64 = TAG_SET | TAG_MUTABLE;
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
/// The largest kind. A tag is a kind up to it, or a twin kind with
/// `TAG_MUTABLE`; any other tag is malformed.
pub const TAG_LAST: u64 = TAG_MACRO;

/// One compare: a tag passes when `tag & mask == bits`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TagMatch {
    pub mask: u64,
    pub bits: u64,
}

impl TagMatch {
    /// The compare that passes `tag` alone.
    const fn exact(tag: u64) -> TagMatch {
        TagMatch {
            mask: u64::MAX,
            bits: tag,
        }
    }

    /// The compare that passes `kind` and its mutable twin.
    const fn either_twin(kind: u64) -> TagMatch {
        TagMatch {
            mask: !TAG_MUTABLE,
            bits: kind,
        }
    }
}

/// A type test that emitted code makes. A tag passes when any of its pairs
/// matches it.
#[derive(Clone, Copy, Debug)]
pub struct TagTest(&'static [TagMatch]);

impl TagTest {
    /// A string or an @string.
    pub const STRING: TagTest = TagTest(&[TagMatch::either_twin(TAG_STRING)]);
    /// A bytes value or an @bytes value.
    pub const BYTES: TagTest = TagTest(&[TagMatch::either_twin(TAG_BYTES)]);
    /// An immutable array.
    pub const ARRAY: TagTest = TagTest(&[TagMatch::exact(TAG_ARRAY)]);
    /// An @array.
    pub const ARRAY_MUT: TagTest = TagTest(&[TagMatch::exact(TAG_ARRAY_MUT)]);
    /// An immutable struct.
    pub const STRUCT: TagTest = TagTest(&[TagMatch::exact(TAG_STRUCT)]);
    /// An @struct.
    pub const STRUCT_MUT: TagTest = TagTest(&[TagMatch::exact(TAG_STRUCT_MUT)]);
    /// An immutable set.
    pub const SET: TagTest = TagTest(&[TagMatch::exact(TAG_SET)]);
    /// An @set.
    pub const SET_MUT: TagTest = TagTest(&[TagMatch::exact(TAG_SET_MUT)]);

    /// The pairs an emitter compiles, any one of which passes a tag.
    pub fn pairs(self) -> &'static [TagMatch] {
        self.0
    }

    /// Whether `tag` passes this test.
    pub fn matches(self, tag: u64) -> bool {
        self.0.iter().any(|pair| tag & pair.mask == pair.bits)
    }
}

/// The tag a value stamps when it points at a heap object of type `tag`.
///
/// # Panics
/// On [`HeapTag::Float`]: every float is an immediate, so no float object is
/// ever allocated.
pub(crate) fn heap_value_tag(tag: HeapTag) -> u64 {
    match tag {
        HeapTag::LString => TAG_STRING,
        HeapTag::LStringMut => TAG_STRING_MUT,
        HeapTag::LArray => TAG_ARRAY,
        HeapTag::LArrayMut => TAG_ARRAY_MUT,
        HeapTag::LStruct => TAG_STRUCT,
        HeapTag::LStructMut => TAG_STRUCT_MUT,
        HeapTag::Pair => TAG_CONS,
        HeapTag::Closure => TAG_CLOSURE,
        HeapTag::LBytes => TAG_BYTES,
        HeapTag::LBytesMut => TAG_BYTES_MUT,
        HeapTag::LSet => TAG_SET,
        HeapTag::LSetMut => TAG_SET_MUT,
        HeapTag::LBox => TAG_LBOX,
        HeapTag::CaptureCell => TAG_CAPTURE_CELL,
        HeapTag::Fiber => TAG_FIBER,
        HeapTag::Syntax => TAG_SYNTAX,
        HeapTag::FFISignature => TAG_FFI_SIG,
        HeapTag::FFIType => TAG_FFI_TYPE,
        HeapTag::LibHandle => TAG_LIB_HANDLE,
        HeapTag::ManagedPointer => TAG_MANAGED_PTR,
        HeapTag::External => TAG_EXTERNAL,
        HeapTag::Parameter => TAG_PARAMETER,
        HeapTag::ThreadHandle => TAG_THREAD,
        HeapTag::ClosureTemplate => TAG_CLOSURE_TEMPLATE,
        HeapTag::Macro => TAG_MACRO,
        HeapTag::Float => {
            panic!("HeapObject::Float must not be allocated — floats are immediate")
        }
    }
}

/// Every tag a value can carry, each as `name=tag`, joined by commas. An image
/// records it in its fingerprint, because a stored value keeps its tag.
pub(crate) fn tag_encoding() -> String {
    let mut parts = Vec::new();
    for kind in 0..=TAG_LAST {
        for tag in [kind, kind | TAG_MUTABLE] {
            if let Some(name) = Value::known_tag_name(tag) {
                parts.push(format!("{name}={tag}"));
            }
        }
    }
    parts.join(",")
}

impl Value {
    /// The byte offset of the tag inside a `Value`, for code that reads or
    /// writes a value in memory as its two words.
    pub const TAG_OFFSET: usize = std::mem::offset_of!(Value, tag);

    /// A heap value at `ptr`, the backing of a slice or a payload rather than
    /// an object, for code that asks which region owns that address. It reads
    /// as an array, and nothing may dereference it.
    pub fn at_backing(ptr: *const ()) -> Value {
        Value::from_heap_ptr(ptr, TAG_ARRAY)
    }

    /// The tag and the payload, for a value that crosses a boundary unread:
    /// into compiled code, linear memory or an image.
    #[inline]
    pub fn to_bits(self) -> (u64, u64) {
        (self.tag, self.payload)
    }

    /// The value whose two words [`Value::to_bits`] answered. Bits from any
    /// other source make a heap value that points nowhere.
    #[inline]
    pub fn from_bits(tag: u64, payload: u64) -> Value {
        Value { tag, payload }
    }
}

#[cfg(test)]
mod tests;
