// audited: 2026-12-20
//! The per-variant answers of a heap object: its tag, its trait table, its value tag, its type name, and its debug form.
//!
//! docs/impl/values.md

use super::*;

impl HeapObject {
    /// Get the type tag for this heap object.
    #[inline]
    pub fn tag(&self) -> HeapTag {
        match self {
            HeapObject::LString { .. } => HeapTag::LString,
            HeapObject::Pair(_) => HeapTag::Pair,
            HeapObject::LArrayMut { .. } => HeapTag::LArrayMut,
            HeapObject::LStructMut { .. } => HeapTag::LStructMut,
            HeapObject::LStruct { .. } => HeapTag::LStruct,
            HeapObject::Closure { .. } => HeapTag::Closure,
            HeapObject::LArray { .. } => HeapTag::LArray,
            HeapObject::LStringMut { .. } => HeapTag::LStringMut,
            HeapObject::LBytes { .. } => HeapTag::LBytes,
            HeapObject::LBytesMut { .. } => HeapTag::LBytesMut,
            HeapObject::LBox { .. } => HeapTag::LBox,
            HeapObject::CaptureCell { .. } => HeapTag::CaptureCell,
            HeapObject::Float(_) => HeapTag::Float,
            HeapObject::LibHandle(_) => HeapTag::LibHandle,
            HeapObject::ThreadHandle { .. } => HeapTag::ThreadHandle,
            HeapObject::Fiber { .. } => HeapTag::Fiber,
            HeapObject::Syntax { .. } => HeapTag::Syntax,
            HeapObject::FFISignature(_, _) => HeapTag::FFISignature,
            HeapObject::FFIType(_) => HeapTag::FFIType,
            HeapObject::ManagedPointer { .. } => HeapTag::ManagedPointer,
            HeapObject::External { .. } => HeapTag::External,
            HeapObject::Parameter { .. } => HeapTag::Parameter,
            HeapObject::LSet { .. } => HeapTag::LSet,
            HeapObject::LSetMut { .. } => HeapTag::LSetMut,
            HeapObject::ClosureTemplate(_) => HeapTag::ClosureTemplate,
            HeapObject::Macro { .. } => HeapTag::Macro,
        }
    }

    /// Read the trait table attached to this object, or `Value::NIL` if it has
    /// none (the 5 infrastructure variants, or a never-traited object). This is
    /// the single read site for the `traits` side-field. `traitregistry::
    /// get_traitset` (the `Value` entry point) and the region cross-ref scan
    /// (`find_object_cross_refs`) both go through it, and the field is
    /// enumerated in exactly one place, `traits_slot`. The trait table
    /// is a cross-region edge like any other content field, and must be
    /// RC-tracked symmetrically (Rule 5/7).
    #[inline]
    pub fn traits(&self) -> Value {
        self.traits_slot().copied().unwrap_or(Value::NIL)
    }

    /// The `traits` field itself, or `None` for the 5 infrastructure variants.
    /// A writer that answers the field later names it by this address: a
    /// copied store shell's field, or a field a detach in place clears
    /// (docs/impl/send/detach.md).
    #[inline]
    pub(crate) fn traits_slot(&self) -> Option<&Value> {
        match self {
            HeapObject::LString { traits, .. }
            | HeapObject::LArray { traits, .. }
            | HeapObject::LArrayMut { traits, .. }
            | HeapObject::LStruct { traits, .. }
            | HeapObject::LStructMut { traits, .. }
            | HeapObject::LStringMut { traits, .. }
            | HeapObject::LBytes { traits, .. }
            | HeapObject::LBytesMut { traits, .. }
            | HeapObject::LSet { traits, .. }
            | HeapObject::LSetMut { traits, .. }
            | HeapObject::Closure { traits, .. }
            | HeapObject::LBox { traits, .. }
            | HeapObject::CaptureCell { traits, .. }
            | HeapObject::Fiber { traits, .. }
            | HeapObject::Syntax { traits, .. }
            | HeapObject::ManagedPointer { traits, .. }
            | HeapObject::External { traits, .. }
            | HeapObject::Parameter { traits, .. }
            | HeapObject::ThreadHandle { traits, .. }
            | HeapObject::Macro { traits, .. } => Some(traits),
            HeapObject::Pair(pair) => Some(&pair.traits),
            HeapObject::Float(_)
            | HeapObject::LibHandle(_)
            | HeapObject::FFISignature(_, _)
            | HeapObject::FFIType(_)
            | HeapObject::ClosureTemplate(_) => None,
        }
    }

    /// The value tag this heap object stamps: the allocator writes it into the
    /// returned `Value`. Panics on a float, which is never allocated.
    #[inline]
    pub fn value_tag(&self) -> u64 {
        crate::value::repr::tag::heap_value_tag(self.tag())
    }

    /// The type name of this object: its value tag's entry in the one table
    /// of type names, or an external object's own name.
    pub fn type_name(&self) -> &'static str {
        match self {
            HeapObject::External { obj, .. } => obj.type_name,
            // Never allocated, so it has no value tag to look up.
            HeapObject::Float(_) => "float",
            _ => crate::value::repr::tag_type_name(self.value_tag())
                .expect("every heap value tag but an external's names its type"),
        }
    }
}

impl std::fmt::Debug for HeapObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HeapObject::LString { s, .. } => {
                write!(f, "\"{}\"", String::from_utf8_lossy(s.as_slice()))
            }
            HeapObject::Pair(c) => write!(f, "({:?} . {:?})", c.first, c.rest),
            HeapObject::LArrayMut { data, .. } => {
                if let Some(read) = data.try_read() {
                    write!(f, "{:?}", &*read)
                } else {
                    write!(f, "[<borrowed>]")
                }
            }
            HeapObject::LStructMut { .. } => write!(f, "<@struct>"),
            HeapObject::LStruct { .. } => write!(f, "<struct>"),
            HeapObject::Closure { .. } => write!(f, "<closure>"),
            HeapObject::LArray { elements, .. } => {
                write!(f, "[")?;
                for (i, v) in elements.iter().enumerate() {
                    if i > 0 {
                        write!(f, " ")?;
                    }
                    write!(f, "{:?}", v)?;
                }
                write!(f, "]")
            }
            HeapObject::LStringMut { data, .. } => {
                if let Some(read) = data.try_read() {
                    write!(f, "@\"{}\"", String::from_utf8_lossy(&read))
                } else {
                    write!(f, "@\"<borrowed>\"")
                }
            }
            HeapObject::LBytes { data, .. } => {
                write!(f, "#bytes[")?;
                for (i, byte) in data.iter().enumerate() {
                    if i > 0 {
                        write!(f, " ")?;
                    }
                    write!(f, "{:02x}", byte)?;
                }
                write!(f, "]")
            }
            HeapObject::LBytesMut { data, .. } => {
                if let Some(read) = data.try_read() {
                    write!(f, "#@bytes[")?;
                    for (i, byte) in read.iter().enumerate() {
                        if i > 0 {
                            write!(f, " ")?;
                        }
                        write!(f, "{:02x}", byte)?;
                    }
                    write!(f, "]")
                } else {
                    write!(f, "#@bytes[<borrowed>]")
                }
            }
            HeapObject::LBox { .. } => write!(f, "<box>"),
            HeapObject::CaptureCell { .. } => write!(f, "<capture-cell>"),
            HeapObject::Float(n) => write!(f, "{}", n),
            HeapObject::LibHandle(id) => write!(f, "<lib-handle:{}>", id),
            HeapObject::ThreadHandle { .. } => write!(f, "<thread-handle>"),
            HeapObject::Fiber { handle, .. } => match handle.try_with(|fib| fib.status.as_str()) {
                Some(status) => write!(f, "<fiber:{}>", status),
                None => write!(f, "<fiber:taken>"),
            },
            HeapObject::Syntax { syntax, .. } => write!(f, "#<syntax:{}>", syntax),
            HeapObject::FFISignature(_, _) => write!(f, "<ffi-signature>"),
            HeapObject::FFIType(desc) => write!(f, "<ffi-type:{:?}>", desc),
            HeapObject::ManagedPointer { addr, .. } => match addr.get() {
                Some(a) => write!(f, "<managed-pointer 0x{:x}>", a),
                None => write!(f, "<freed-pointer>"),
            },
            HeapObject::External { obj, .. } => write!(f, "#<{}>", obj.type_name),
            HeapObject::Parameter { id, .. } => write!(f, "<parameter:{}>", id),
            HeapObject::LSet { data, .. } => write!(f, "LSet({:?})", data),
            HeapObject::LSetMut { data, .. } => match data.try_read() {
                Some(read) => write!(f, "LSetMut({:?})", read.iter().collect::<Vec<_>>()),
                None => write!(f, "LSetMut(<borrowed>)"),
            },
            HeapObject::ClosureTemplate(_) => write!(f, "<closure-template>"),
            HeapObject::Macro { mac, .. } => write!(f, "#<macro {:?}>", mac.name()),
        }
    }
}
