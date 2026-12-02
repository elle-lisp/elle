// audited: 2026-12-01
//! `malformed_reason` admits a tag exactly when a `TAG_*` constant names it.
//!
//! docs/impl/values.md

use super::*;

/// A torn slot can spell any tag, and the park and resume tripwires read this
/// check alone. The counter-factual bounded the tag by the largest constant,
/// so tag 25, which no constant names, passed as a live value.
#[test]
fn a_tag_no_constant_names_is_malformed() {
    // Aligned and past the first page, so only the tag decides.
    let payload = 0x10000 as *const ();
    for tag in 0..=64u64 {
        let v = Value::from_heap_ptr(payload, tag);
        let named = v.tag_name() != "invalid";
        assert_eq!(
            v.malformed_reason().is_none(),
            named,
            "tag {tag}: tag_name says {:?}, malformed_reason says {:?}",
            v.tag_name(),
            v.malformed_reason(),
        );
    }
}
