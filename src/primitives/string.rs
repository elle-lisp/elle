// audited: 2026-12-24
//! The string primitives: case, search, split, replace, trim, join, repeat, and the @string constructor.
//!
//! docs/strings.md
//!
//! `tests/lang/prim-string.lisp` pins them; the segmentation table's version
//! pin is `newest_matches_dep` in src/segment.rs. The reads by byte offset
//! live in `cursor`, the writes that keep the graphemes in `write`, and what two
//! graphemes do where they meet in `seam`.

use crate::primitives::ctx::NativeCtx;
use crate::primitives::def::{RegionEffect, RetType};
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_ERROR, SIG_OK};
use crate::value::types::Arity;
use crate::value::Value;

/// The text of `$val`, a string or an @string, or return the error `as_text`
/// answers for it. Defined before the submodules, so that `ops` sees it.
macro_rules! text {
    ($ctx:expr, $val:expr, $name:expr) => {
        match as_text($val, $name, $ctx) {
            Ok(text) => text,
            Err(e) => return e,
        }
    };
}

pub(crate) mod codepoints;
pub(crate) mod cursor;
mod ops;
pub(crate) mod seam;
pub(crate) mod write;
pub(crate) use ops::*;

/// The text of a string or an @string argument, or the error `prim_name`
/// emits for any other value.
pub(crate) fn as_text(
    val: &Value,
    prim_name: &str,
    ctx: &mut NativeCtx,
) -> Result<String, (SignalBits, Value)> {
    match val.with_text(str::to_string) {
        Some(text) => Ok(text),
        None => {
            let message = format!(
                "{}: expected string or @string, got {}",
                prim_name,
                val.type_name()
            );
            Err((SIG_ERROR, ctx.error("type-error", message)))
        }
    }
}

/// The answer of an operation over a string or an @string subject: an
/// @string when the subject is one, and a string otherwise.
fn like_subject(ctx: &mut NativeCtx<'_>, subject: &Value, text: String) -> Value {
    if subject.is_string_mut() {
        ctx.string_mut(text)
    } else {
        ctx.string(text)
    }
}

/// Convert string or buffer to uppercase
pub(crate) fn prim_string_upcase(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let s = text!(ctx, &args[0], "string-upcase");
    (SIG_OK, like_subject(ctx, &args[0], s.to_uppercase()))
}

/// Convert string or buffer to lowercase
pub(crate) fn prim_string_downcase(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let s = text!(ctx, &args[0], "string-downcase");
    (SIG_OK, like_subject(ctx, &args[0], s.to_lowercase()))
}

/// Find the grapheme index of a substring, with optional start offset
pub(crate) fn prim_string_find(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let haystack = text!(ctx, &args[0], "string/find");
    let needle = text!(ctx, &args[1], "string/find");

    let offset = if args.len() == 3 {
        match args[2].as_int() {
            Some(n) if n >= 0 => n as usize,
            Some(_) => return (SIG_OK, Value::NIL),
            None => {
                return (
                    SIG_ERROR,
                    ctx.error(
                        "type-error",
                        format!(
                            "string/find: offset must be integer, got {}",
                            args[2].type_name()
                        ),
                    ),
                )
            }
        }
    } else {
        0
    };

    let graphemes: Vec<&str> =
        crate::segment::graphemes(&haystack, ctx.unicode_generation()).collect();

    if offset > graphemes.len() {
        return (SIG_OK, Value::NIL);
    }

    // Build the substring from offset onwards, then search
    let search_start_byte: usize = graphemes[..offset].iter().map(|g| g.len()).sum();
    match haystack[search_start_byte..].find(&needle) {
        Some(byte_pos) => {
            // Convert byte position back to grapheme index
            let abs_byte = search_start_byte + byte_pos;
            let mut byte_idx = 0;
            for (grapheme_idx, g) in graphemes.iter().enumerate() {
                if byte_idx == abs_byte {
                    return (SIG_OK, Value::int(grapheme_idx as i64));
                }
                byte_idx += g.len();
            }
            // byte_pos pointed to end of string
            (SIG_OK, Value::NIL)
        }
        None => (SIG_OK, Value::NIL),
    }
}

/// Percent-encode a string per RFC 3986.
/// Unreserved characters (A-Z, a-z, 0-9, '-', '.', '_', '~') pass through.
/// All others are percent-encoded as %XX with uppercase hex.
pub(crate) fn prim_uri_encode(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let s = text!(ctx, &args[0], "uri-encode");
    let mut encoded = String::with_capacity(s.len());
    for byte in s.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(*byte as char);
            }
            _ => {
                encoded.push('%');
                encoded.push(
                    char::from_digit((*byte >> 4) as u32, 16)
                        .unwrap()
                        .to_ascii_uppercase(),
                );
                encoded.push(
                    char::from_digit((*byte & 0x0f) as u32, 16)
                        .unwrap()
                        .to_ascii_uppercase(),
                );
            }
        }
    }
    (SIG_OK, ctx.string(encoded.as_str()))
}

/// Create an @string from strings, @strings, and bytes or @bytes that hold
/// UTF-8. The parts join first and the whole is checked once, so a code point
/// may span two bytes parts. Two text parts keep their graphemes apart, and
/// nothing goes beside a bytes part. An integer is no part: a byte is not text.
pub(crate) fn prim_string_mut(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let gen = ctx.unicode_generation();
    let mut bytes = Vec::with_capacity(args.len());
    // The last part that was not empty, when it was text.
    let mut before = String::new();
    for (i, arg) in args.iter().enumerate() {
        if let Some(text) = arg.with_text(str::to_string) {
            if seam::meets(&before, &text, gen) {
                bytes.extend_from_slice(seam::JOINER.as_bytes());
            }
            bytes.extend_from_slice(text.as_bytes());
            if !text.is_empty() {
                before = text;
            }
            continue;
        }
        let start = bytes.len();
        if let Some(data) = arg.as_bytes() {
            bytes.extend_from_slice(data);
        } else if let Some(held) = arg.bytes_mut_read() {
            bytes.extend_from_slice(&held);
        } else {
            let message = format!(
                "@string: expected string, @string, bytes or @bytes, got {} at position {}",
                arg.type_name(),
                i
            );
            return (SIG_ERROR, ctx.error("type-error", message));
        }
        if bytes.len() > start {
            before.clear();
        }
    }
    match String::from_utf8(bytes) {
        Ok(text) => (SIG_OK, ctx.string_mut(text)),
        Err(e) => {
            let message = format!("@string: the bytes are not UTF-8: {}", e.utf8_error());
            (SIG_ERROR, ctx.error("encoding-error", message))
        }
    }
}

/// Return the UTF-8 byte length of a string (not grapheme count).
pub(crate) fn prim_string_size_of(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    if let Some(byte_len) = args[0].with_string(|s| s.len()) {
        return (SIG_OK, Value::int(byte_len as i64));
    }
    if let Some(bytes) = args[0].string_mut_read() {
        return (SIG_OK, Value::int(bytes.len() as i64));
    }
    type_error!(ctx, args[0], "string/size-of", "string or @string")
}

/// Repeat a string N times
pub(crate) fn prim_string_repeat(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let s = text!(ctx, &args[0], "string/repeat");
    let n = if let Some(i) = args[1].as_int() {
        if i < 0 {
            return (
                SIG_ERROR,
                ctx.error(
                    "type-error",
                    "string/repeat: count must be non-negative".to_string(),
                ),
            );
        }
        i as usize
    } else {
        return type_error!(ctx, args[1], "string/repeat", "integer count");
    };
    // Every copy meets the next alike.
    let joiner = if seam::meets(&s, &s, ctx.unicode_generation()) {
        seam::JOINER
    } else {
        ""
    };
    (SIG_OK, ctx.string(vec![s.as_str(); n].join(joiner)))
}

// Declarative primitive definitions for string module.
primitive! {
    "@string" => prim_string_mut {
        ret: RetType::MutableString,
        signal: Signal::errors(),
        arity: Arity::AtLeast(0),
        doc: "Create a mutable string from strings, @strings, and bytes or @bytes that hold UTF-8. Bytes that are not UTF-8 emit an :encoding-error.",
        category: "string",
        example: "(@string \"hel\" (bytes 108 111)) #=> @\"hello\"",
        effect: RegionEffect::Fresh,
    }
    "string/uppercase" => prim_string_upcase {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Convert string to uppercase.",
        params: &["s"],
        category: "string",
        example: "(string/uppercase \"hello\") #=> \"HELLO\"",
        aliases: &["string/upcase", "string-upcase"],
        effect: RegionEffect::Fresh,
    }
    "string/lowercase" => prim_string_downcase {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Convert string to lowercase.",
        params: &["s"],
        category: "string",
        example: "(string/lowercase \"HELLO\") #=> \"hello\"",
        aliases: &["string/downcase", "string-downcase"],
        effect: RegionEffect::Fresh,
    }
    "string/find" => prim_string_find {
        signal: Signal::errors(),
        arity: Arity::Range(2, 3),
        doc: "Find the grapheme index of a substring, with optional start offset. Returns the index (integer) or nil if not found.",
        params: &["haystack", "needle", "offset"],
        category: "string",
        example: "(string/find \"hello\" \"ll\") #=> 2",
        aliases: &[
            "string-index",
            "string/index",
            "string-find",
            "string/index-of",
        ],
        effect: RegionEffect::Immediate,
    }
    "string/split" => prim_string_split {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Split string by delimiter. Returns an array of substrings (empty strings between consecutive delimiters). Delimiter cannot be empty.",
        params: &["s", "delim"],
        category: "string",
        example: "(string/split \"a,b,c\" \",\") #=> [\"a\" \"b\" \"c\"]",
        aliases: &["string-split"],
        effect: RegionEffect::Fresh,
    }
    "string/replace" => prim_string_replace {
        signal: Signal::errors(),
        arity: Arity::Exact(3),
        doc: "Replace all occurrences of old substring with new.",
        params: &["s", "old", "new"],
        category: "string",
        example: "(string/replace \"hello\" \"l\" \"L\") #=> \"heLLo\"",
        aliases: &["string-replace"],
        effect: RegionEffect::Fresh,
    }
    "string/trim" => prim_string_trim {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Remove leading and trailing whitespace.",
        params: &["s"],
        category: "string",
        example: "(string/trim \"  hello  \") #=> \"hello\"",
        aliases: &["string-trim"],
        effect: RegionEffect::Fresh,
    }
    "string/contains?" => prim_string_contains {
        ret: RetType::Bool,
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Check if string contains substring.",
        params: &["s", "substr"],
        category: "string",
        example: "(string/contains? \"hello\" \"ell\") #=> true",
        effect: RegionEffect::Immediate,
    }
    "string/starts-with?" => prim_string_starts_with {
        ret: RetType::Bool,
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Check if string starts with prefix.",
        params: &["s", "prefix"],
        category: "string",
        example: "(string/starts-with? \"hello\" \"he\") #=> true",
        aliases: &["string-starts-with?"],
        effect: RegionEffect::Immediate,
    }
    "string/ends-with?" => prim_string_ends_with {
        ret: RetType::Bool,
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Check if string ends with suffix.",
        params: &["s", "suffix"],
        category: "string",
        example: "(string/ends-with? \"hello\" \"lo\") #=> true",
        aliases: &["string-ends-with?"],
        effect: RegionEffect::Immediate,
    }
    "string/join" => prim_string_join {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Join list of strings with separator.",
        params: &["lst", "sep"],
        category: "string",
        example: "(string/join (list \"a\" \"b\" \"c\") \",\") #=> \"a,b,c\"",
        aliases: &["string-join"],
        effect: RegionEffect::Fresh,
    }
    "uri-encode" => prim_uri_encode {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Percent-encode a string per RFC 3986.",
        params: &["str"],
        category: "string",
        example: "(uri-encode \"hello world\") ;=> \"hello%20world\"",
        effect: RegionEffect::Fresh,
    }
    "string/size-of" => prim_string_size_of {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Return the UTF-8 byte length of a string.",
        params: &["s"],
        category: "string",
        example: "(string/size-of \"café\") #=> 5",
        effect: RegionEffect::Immediate,
    }
    "string/repeat" => prim_string_repeat {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Repeat a string N times.",
        params: &["s", "n"],
        category: "string",
        example: "(string/repeat \"ab\" 3) #=> \"ababab\"",
        aliases: &["string-repeat"],
        effect: RegionEffect::Fresh,
    }
}
