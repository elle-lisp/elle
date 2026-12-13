// audited: 2026-12-12
//! The wire form of a scalar `Value`, which a body fragment carries: each scalar to its payload and back, never a panic.
//!
//! docs/impl/graft.md

use super::Value;

// HIR derives serde so a body fragment can be encoded (docs/impl/graft.md),
// and a node that holds a datum holds a `Value`. Only a scalar crosses: int,
// float, bool, nil, the empty list, symbol, keyword, a native-fn immediate, and
// an inline string, which a short string literal is (docs/impl/inline.md). A
// symbol and a keyword carry their name's hash, which is the same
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
        } else if let Some(text) = self.as_str() {
            // Not heap, so an inline string: its bytes are the value.
            ScalarPayload::InlineString(text.to_string())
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
            ScalarPayload::InlineString(text) => match Value::inline_string(&text) {
                Some(v) => v,
                None => {
                    return Err(serde::de::Error::custom(format!(
                        "an inline string of {} bytes",
                        text.len()
                    )))
                }
            },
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
    InlineString(String),
}
