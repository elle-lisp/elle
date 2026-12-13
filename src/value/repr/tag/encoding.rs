// audited: 2026-12-12
//! The list of every tag a value can carry, which an image fingerprint records.
//!
//! docs/impl/values.md

use super::{KIND_LAST, TAG_HEAP, TAG_LEN_MASK, TAG_LEN_SHIFT, TAG_MUTABLE};
use crate::value::Value;

/// Every tag a value can carry, each as `name=tag`, joined by commas. An image
/// records it in its fingerprint, because a stored value keeps its tag. The
/// walk covers every kind under every value of the heap, mutable and length
/// bits, so no well-formed tag escapes it.
pub(crate) fn tag_encoding() -> String {
    let mut parts = Vec::new();
    for kind in 0..=KIND_LAST {
        for form in [0, TAG_HEAP, TAG_HEAP | TAG_MUTABLE, TAG_MUTABLE] {
            for len in 0..=(TAG_LEN_MASK >> TAG_LEN_SHIFT) {
                let tag = kind | form | (len << TAG_LEN_SHIFT);
                if let Some(name) = Value::known_tag_name(tag) {
                    parts.push(format!("{name}={tag}"));
                }
            }
        }
    }
    parts.join(",")
}
