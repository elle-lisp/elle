// audited: 2026-12-24
//! The type conversion primitives: number to integer or float, string to number, and any value to string.
//!
//! docs/types.md

use crate::primitives::def::{RegionEffect, RetType};
use crate::primitives::spec::{Kind, Mode, Spec};
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_ERROR, SIG_OK};
use crate::value::types::Arity;
use crate::value::Value;

mod numeric;
mod tostring;
pub(crate) use numeric::{
    prim_number_to_string, prim_parse_float, prim_parse_int, prim_to_float, prim_to_int,
};
pub(crate) use tostring::{prim_string_fuse, prim_to_string};

// Declarative primitive definitions for conversion module.
primitive! {
    "integer" => prim_to_int {
        ret: RetType::Int,
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Convert number to integer (i64). Accepts int (identity) or float (truncation). Use parse-int for string→int.",
        params: &["x"],
        category: "conversion",
        example: "(integer 3.7) #=> 3\n(integer 42) #=> 42",
        aliases: &["int"],
        effect: RegionEffect::Immediate,
    }
    "float" => prim_to_float {
        ret: RetType::Float,
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Convert number to float. Accepts int (→ f64) or float (identity). Use parse-float for string→float.",
        params: &["x"],
        category: "conversion",
        example: "(float 42) #=> 42.0\n(float 3.14) #=> 3.14",
        effect: RegionEffect::Immediate,
    }
    "parse-int" => prim_parse_int {
        ret: RetType::Int,
        signal: Signal::errors(),
        arity: Arity::Range(1, 2),
        doc: "Parse string or keyword to integer. Optional radix (2–36) for base conversion.",
        params: &["s", "radix?"],
        category: "conversion",
        example: "(parse-int \"42\") #=> 42\n(parse-int \"ff\" 16) #=> 255\n(parse-int \"1010\" 2) #=> 10",
        effect: RegionEffect::Immediate,
    }
    "parse-float" => prim_parse_float {
        ret: RetType::Float,
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Parse string or keyword to float.",
        params: &["s"],
        category: "conversion",
        example: "(parse-float \"3.14\") #=> 3.14",
        effect: RegionEffect::Immediate,
    }
    "string" => prim_to_string {
        ret: RetType::String,
        signal: Signal::errors(),
        arity: Arity::AtLeast(0),
        doc: "Convert values to string. Several values make one string, with U+2060 \
              WORD JOINER between two whose graphemes would join. \
              Immutable bytes decode in place: the string lies over the same \
              bytes, and bytes that are not UTF-8 raise :encoding-error.",
        params: &["values"],
        category: "conversion",
        example: "(string \"count: \" 42) #=> \"count: 42\"",
        aliases: &["any->string", "symbol->string"],
        // `string` READS its arguments and returns a FRESH string (every path
        // allocates in the call's own region — see `prim_to_string_single`); it never
        // STORES an argument. `Mixed` would tell the escape analysis it may store
        // every heap arg (the mutual clique), emitting an arg escape-incref the native
        // never balances — one leaked region per heap arg
        // (tests/impl/region-string-concat-leak.lisp). `Fresh` is the truthful effect.
        effect: RegionEffect::Fresh,
        // Over immutable bytes the fresh header is a view into arg 0's pages,
        // counted by the alloc scan; the embed lets the ownership forest see
        // the result hold that region (docs/impl/region/effects.md).
        embeds: &[0],
        // A native with no fixed parameter gives every argument one mode, so
        // each is returned, though the result embeds the first alone.
        spec: Some(Spec::rest(&[], Mode::Returned, Kind::Fresh)),
    }
    "string/fuse" => prim_string_fuse {
        ret: RetType::String,
        signal: Signal::errors(),
        arity: Arity::AtLeast(0),
        doc: "Convert values to string as `string` does, one straight after another, so the \
              graphemes where two meet can join. Use it for text that arrives in pieces.",
        params: &["values"],
        category: "string",
        example: "(string/fuse \"\u{1F44D}\" \"\u{1F3FD}\") #=> \"\u{1F44D}\u{1F3FD}\"",
        effect: RegionEffect::Fresh,
        // As `string`: one value of immutable bytes answers a view of them.
        embeds: &[0],
        spec: Some(Spec::rest(&[], Mode::Returned, Kind::Fresh)),
    }
    "number->string" => prim_number_to_string {
        ret: RetType::String,
        signal: Signal::errors(),
        arity: Arity::Range(1, 2),
        doc: "Convert a number to string. With an optional radix (2–36), converts an integer to the given base (lowercase, no prefix).",
        params: &["n", "radix?"],
        category: "conversion",
        example: "(number->string 42) #=> \"42\"\n(number->string 255 16) #=> \"ff\"\n(number->string -255 16) #=> \"-ff\"",
        effect: RegionEffect::Fresh,
    }
}
