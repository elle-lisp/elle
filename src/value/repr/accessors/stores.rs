// audited: 2026-12-24
//! The accessors of the mutable containers: a read guard or a copy-out for each, and the stores themselves inside `value/`.
//!
//! docs/impl/mutable.md
//! docs/impl/graphemes.md

use super::*;

use crate::value::heap::{deref, HeapObject};
use crate::value::store::{
    ArrayRead, ArrayStore, ByteRead, ByteStore, CellStore, GraphemeCache, SetRead, SetStore,
    StructRead, StructStore,
};

/// The heap object behind `v` when `v` carries `tag`.
#[inline]
fn object_tagged(v: &Value, tag: u64) -> Option<&'static HeapObject> {
    if v.tag == tag {
        // SAFETY: a value whose tag is a heap tag points at a heap object.
        Some(unsafe { deref(*v) })
    } else {
        None
    }
}

impl Value {
    /// Read an `@array`'s elements. `None` for every other value.
    #[inline]
    pub fn array_mut_read(&self) -> Option<ArrayRead<'_>> {
        self.array_store().map(ArrayStore::read)
    }

    /// Read an `@string`'s bytes. `None` for every other value, `@bytes`
    /// included.
    #[inline]
    pub fn string_mut_read(&self) -> Option<ByteRead<'_>> {
        self.string_store().map(ByteStore::read)
    }

    /// Read the bytes of `@bytes`. `None` for every other value, `@string`
    /// included.
    #[inline]
    pub fn bytes_mut_read(&self) -> Option<ByteRead<'_>> {
        self.bytes_store().map(ByteStore::read)
    }

    /// Read an `@struct`'s entries. `None` for every other value.
    #[inline]
    pub fn struct_mut_read(&self) -> Option<StructRead<'_>> {
        self.struct_store().map(StructStore::read)
    }

    /// Read an `@set`'s members. `None` for every other value.
    #[inline]
    pub fn set_mut_read(&self) -> Option<SetRead<'_>> {
        self.set_store().map(SetStore::read)
    }

    /// The elements of an array or an `@array`, copied. `None` for every other
    /// value.
    pub fn array_to_vec(&self) -> Option<Vec<Value>> {
        let mut elements = Vec::new();
        self.array_into(&mut elements).then_some(elements)
    }

    /// Append the elements of an array or an `@array` to `out`, and answer
    /// whether `self` is one. Copies into a buffer the caller keeps, so a
    /// warm buffer allocates nothing (docs/impl/spares.md).
    pub fn array_into(&self, out: &mut Vec<Value>) -> bool {
        match self.array_mut_read() {
            Some(read) => out.extend_from_slice(&read),
            None => match self.as_array() {
                Some(elements) => out.extend_from_slice(elements),
                None => return false,
            },
        }
        true
    }

    /// The entries of a struct or an `@struct` in key order, copied. `None`
    /// for every other value.
    pub fn struct_to_vec(&self) -> Option<Vec<(crate::value::types::TableKey, Value)>> {
        match self.struct_mut_read() {
            Some(read) => Some(read.iter().map(|(k, v)| (*k, *v)).collect()),
            None => self.as_struct().map(<[_]>::to_vec),
        }
    }

    /// Whether a struct or an `@struct` holds `key`, a key that holds nil
    /// included. False for every other value, and for a key no struct holds.
    pub fn struct_holds_key(&self, key: Value) -> bool {
        let Some(key) = crate::value::types::TableKey::from_value(&key) else {
            return false;
        };
        match self.struct_mut_read() {
            Some(read) => read.contains_key(&key),
            None => self
                .as_struct()
                .is_some_and(|entries| crate::value::sorted_struct_contains(entries, &key)),
        }
    }

    /// Run `f` while a write holds the extent of this `@array`, `@string` or
    /// `@bytes`, as the store's own edit does. `None` for every other value.
    /// Nothing in the crate runs Elle code inside a write, so only a test can
    /// ask what a step does there.
    #[cfg(test)]
    pub(crate) fn while_written<R>(&self, f: impl FnOnce() -> R) -> Option<R> {
        if let Some(store) = self.array_store() {
            return Some(store.with_slice_mut(|_| f()));
        }
        let store = self.string_store().or_else(|| self.bytes_store())?;
        Some(store.with_slice_mut(|_| f()))
    }

    /// The value in a user box.
    #[inline]
    pub fn lbox_get(&self) -> Option<Value> {
        self.lbox_store().map(CellStore::get)
    }

    /// The value in a compiler capture cell.
    #[inline]
    pub fn capture_cell_get(&self) -> Option<Value> {
        self.capture_cell_store().map(CellStore::get)
    }

    #[inline]
    pub(in crate::value) fn array_store(&self) -> Option<&'static ArrayStore> {
        match object_tagged(self, TAG_ARRAY_MUT)? {
            HeapObject::LArrayMut { data, .. } => Some(data),
            _ => None,
        }
    }

    #[inline]
    pub(in crate::value) fn string_store(&self) -> Option<&'static ByteStore> {
        match object_tagged(self, TAG_STRING_MUT)? {
            HeapObject::LStringMut { data, .. } => Some(data),
            _ => None,
        }
    }

    /// The grapheme cache in the shell of a heap string or an `@string`.
    /// `None` for an inline string, which has no shell, and for every other
    /// value.
    #[inline]
    pub(in crate::value) fn grapheme_cache(&self) -> Option<&'static GraphemeCache> {
        let object =
            object_tagged(self, TAG_STRING).or_else(|| object_tagged(self, TAG_STRING_MUT))?;
        match object {
            HeapObject::LString { graphemes, .. } | HeapObject::LStringMut { graphemes, .. } => {
                Some(graphemes)
            }
            _ => None,
        }
    }

    #[inline]
    pub(in crate::value) fn bytes_store(&self) -> Option<&'static ByteStore> {
        match object_tagged(self, TAG_BYTES_MUT)? {
            HeapObject::LBytesMut { data, .. } => Some(data),
            _ => None,
        }
    }

    #[inline]
    pub(in crate::value) fn struct_store(&self) -> Option<&'static StructStore> {
        match object_tagged(self, TAG_STRUCT_MUT)? {
            HeapObject::LStructMut { data, .. } => Some(data),
            _ => None,
        }
    }

    #[inline]
    pub(in crate::value) fn set_store(&self) -> Option<&'static SetStore> {
        match object_tagged(self, TAG_SET_MUT)? {
            HeapObject::LSetMut { data, .. } => Some(data),
            _ => None,
        }
    }

    #[inline]
    pub(in crate::value) fn lbox_store(&self) -> Option<&'static CellStore> {
        match object_tagged(self, TAG_LBOX)? {
            HeapObject::LBox { cell, .. } => Some(cell),
            _ => None,
        }
    }

    #[inline]
    pub(in crate::value) fn capture_cell_store(&self) -> Option<&'static CellStore> {
        match object_tagged(self, TAG_CAPTURE_CELL)? {
            HeapObject::CaptureCell { cell, .. } => Some(cell),
            _ => None,
        }
    }
}
