// audited: 2026-12-12
//! The walk's arm for an immediate: what the policy answers for a value with no heap object, and the spelling it leaves.
//!
//! docs/impl/send/walk.md
//! docs/impl/image/sealing.md
//!
//! An immediate needs no scratch region, so a parcel whose root is one asks
//! this arm alone (docs/impl/send/parcel.md).

use crate::value::repr::{
    TAG_EMPTY_LIST, TAG_FALSE, TAG_FLOAT, TAG_INT, TAG_KEYWORD, TAG_NATIVE_FN, TAG_NIL, TAG_SYMBOL,
    TAG_TRUE,
};
use crate::value::Value;

use super::policy::Class;
use super::walk::Walk;
use super::{primitive_name, ImageError};

/// Answer the immediate `v` as its own copy, or refuse it.
pub(super) fn copy_immediate(v: Value, walk: &mut Walk) -> Result<Value, ImageError> {
    // An inline string's bytes are its payload, so it is its own copy in any
    // process (docs/impl/inline.md).
    if v.is_string() {
        return Ok(v);
    }
    match v.to_bits().0 {
        TAG_INT | TAG_FLOAT | TAG_NIL | TAG_TRUE | TAG_FALSE | TAG_EMPTY_LIST => Ok(v),
        // A symbol and a keyword payload are name hashes, so the value means
        // the same thing in every process; only the spelling has to travel
        // beside it.
        TAG_SYMBOL | TAG_KEYWORD => {
            walk.note_name(v);
            Ok(v)
        }
        // A native-fn is its `prim_id`, which means nothing in another process
        // — so it crosses an image only if a canonical name carries it, and a
        // move carries the id itself. The emitter records the slot; this is
        // where an unnameable def fails, at the value.
        TAG_NATIVE_FN => {
            walk.unless_admitted(Class::ProcessLocal, || primitive_name(v).map(drop))?;
            Ok(v)
        }
        _ => Err(walk.policy.refused(
            Class::Resource,
            format!("immediate {} is not portable data", v.type_name()),
        )),
    }
}
