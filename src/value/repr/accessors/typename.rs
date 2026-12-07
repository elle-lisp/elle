// audited: 2026-12-07
//! The type name of each built-in tag, and the keyword `type-of` answers for it, read from one table the build fills.
//!
//! docs/impl/symbol.md
//! docs/types.md

use super::*;
use crate::value::repr::{
    TAG_CLOSURE_TEMPLATE, TAG_CPOINTER, TAG_EMPTY_LIST, TAG_FLOAT, TAG_INT, TAG_KEYWORD, TAG_LAST,
    TAG_MACRO, TAG_NATIVE_FN, TAG_NIL, TAG_SYMBOL,
};

/// One entry past the largest tag.
const TAG_COUNT: usize = TAG_LAST as usize + 1;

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

/// [`ENTRIES`] indexed by tag. A tag listed twice fails the build.
const NAMES: [Option<&str>; TAG_COUNT] = {
    let mut names = [None; TAG_COUNT];
    let mut i = 0;
    while i < ENTRIES.len() {
        let (tag, name) = ENTRIES[i];
        assert!(names[tag as usize].is_none(), "a tag listed twice");
        names[tag as usize] = Some(name);
        i += 1;
    }
    names
};

/// The keyword hash of each name in [`NAMES`], computed when the crate
/// compiles.
const KEYWORDS: [u64; TAG_COUNT] = {
    let mut hashes = [0; TAG_COUNT];
    let mut tag = 0;
    while tag < TAG_COUNT {
        if let Some(name) = NAMES[tag] {
            hashes[tag] = crate::value::keyword::keyword_hash(name);
        }
        tag += 1;
    }
    hashes
};

/// The type name of a value with tag `tag`, where the tag alone decides it.
pub(crate) fn tag_type_name(tag: u64) -> Option<&'static str> {
    NAMES.get(tag as usize).copied().flatten()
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
        match tag_type_name(self.tag) {
            Some(_) => Value::keyword_from_hash(KEYWORDS[self.tag as usize]),
            None => Value::keyword(self.type_name()),
        }
    }
}
