// audited: 2026-12-12
//! The type name of each built-in tag, and the keyword `type-of` answers for it, read from one table the build fills.
//!
//! docs/impl/symbol.md
//! docs/types.md

use super::*;
use crate::value::repr::{
    KIND_LAST, KIND_MASK, TAG_CLOSURE_TEMPLATE, TAG_CPOINTER, TAG_EMPTY_LIST, TAG_FLOAT, TAG_INT,
    TAG_KEYWORD, TAG_MACRO, TAG_MUTABLE, TAG_NATIVE_FN, TAG_NIL, TAG_SYMBOL,
};

/// One entry past the largest kind.
const KIND_COUNT: usize = KIND_LAST as usize + 1;

/// A slot for every kind, then one for every kind's mutable twin.
const SLOT_COUNT: usize = 2 * KIND_COUNT;

/// The table slot of `tag`: its kind's own slot, or the slot past every kind
/// for a twin. The heap bit and an inline length name no slot of their own, so
/// an inline string and a heap string share the string's. `None` for a kind
/// past the last.
const fn slot(tag: u64) -> Option<usize> {
    let kind = tag & KIND_MASK;
    if kind > KIND_LAST {
        None
    } else if tag & TAG_MUTABLE == 0 {
        Some(kind as usize)
    } else {
        Some(KIND_COUNT + kind as usize)
    }
}

/// Each tag whose type name the tag alone decides, with that name. An
/// external object's name lives in the object, so its tag is absent, as is
/// a tag no value carries.
const ENTRIES: [(u64, &str); 34] = [
    (TAG_NIL, "nil"),
    (TAG_EMPTY_LIST, "list"),
    (TAG_TRUE, "boolean"),
    (TAG_FALSE, "boolean"),
    (TAG_INT, "integer"),
    (TAG_FLOAT, "float"),
    (TAG_SYMBOL, "symbol"),
    (TAG_KEYWORD, "keyword"),
    (TAG_CPOINTER, "ptr"),
    (TAG_NATIVE_FN, "native-fn"),
    (TAG_STRING, "string"),
    (TAG_STRING_MUT, "@string"),
    (TAG_CONS, "list"),
    (TAG_ARRAY, "array"),
    (TAG_ARRAY_MUT, "@array"),
    (TAG_STRUCT, "struct"),
    (TAG_STRUCT_MUT, "@struct"),
    (TAG_CLOSURE, "closure"),
    (TAG_BYTES, "bytes"),
    (TAG_BYTES_MUT, "@bytes"),
    (TAG_SET, "set"),
    (TAG_SET_MUT, "@set"),
    (TAG_LBOX, "box"),
    (TAG_CAPTURE_CELL, "capture-cell"),
    (TAG_FIBER, "fiber"),
    (TAG_SYNTAX, "syntax"),
    (TAG_FFI_SIG, "ffi-signature"),
    (TAG_FFI_TYPE, "ffi-type"),
    (TAG_LIB_HANDLE, "library-handle"),
    (TAG_MANAGED_PTR, "ptr"),
    (TAG_PARAMETER, "parameter"),
    (TAG_THREAD, "thread-handle"),
    (TAG_CLOSURE_TEMPLATE, "closure-template"),
    (TAG_MACRO, "macro"),
];

/// [`ENTRIES`] indexed by [`slot`]. A tag listed twice, or a tag with no
/// slot, fails the build.
const NAMES: [Option<&str>; SLOT_COUNT] = {
    let mut names = [None; SLOT_COUNT];
    let mut i = 0;
    while i < ENTRIES.len() {
        let (tag, name) = ENTRIES[i];
        let at = match slot(tag) {
            Some(at) => at,
            None => panic!("a tag with no slot"),
        };
        assert!(names[at].is_none(), "a tag listed twice");
        names[at] = Some(name);
        i += 1;
    }
    names
};

/// The keyword hash of each name in [`NAMES`], computed when the crate
/// compiles.
const KEYWORDS: [u64; SLOT_COUNT] = {
    let mut hashes = [0; SLOT_COUNT];
    let mut at = 0;
    while at < SLOT_COUNT {
        if let Some(name) = NAMES[at] {
            hashes[at] = crate::value::keyword::keyword_hash(name);
        }
        at += 1;
    }
    hashes
};

/// The type name of a value with tag `tag`, where the tag alone decides it.
pub(crate) fn tag_type_name(tag: u64) -> Option<&'static str> {
    NAMES[slot(tag)?]
}

/// Every type name a tag alone decides, for a check that a name is a type.
#[cfg(test)]
pub(crate) fn type_names() -> impl Iterator<Item = &'static str> {
    ENTRIES.iter().map(|(_, name)| *name)
}

impl Value {
    /// The type name `type-of` spells for this value.
    pub fn type_name(&self) -> &'static str {
        tag_type_name(self.tag)
            .or_else(|| self.external_type_name())
            .unwrap_or("unknown")
    }

    /// The keyword `type-of` answers for this value. Only an external
    /// object's name is hashed here.
    pub fn type_keyword(&self) -> Value {
        match slot(self.tag).filter(|&at| NAMES[at].is_some()) {
            Some(at) => Value::keyword_from_hash(KEYWORDS[at]),
            None => Value::keyword(self.type_name()),
        }
    }
}
