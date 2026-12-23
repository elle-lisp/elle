// audited: 2026-12-21
//! The code point primitives: a string's scalar values, the string of scalar values, and the code points of a break class.
//!
//! docs/unicode.md

use super::as_text;
use crate::primitives::def::{RegionEffect, RetType};
use crate::segment::{break_ranges, BreakClass};
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_ERROR, SIG_OK};
use crate::value::keyword::keyword_hash;
use crate::value::types::Arity;
use crate::value::Value;

/// (string/codepoints s) → array of integers
pub(crate) fn prim_string_codepoints(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let s = text!(ctx, &args[0], "string/codepoints");
    let points: Vec<Value> = s.chars().map(|c| Value::int(c as i64)).collect();
    (SIG_OK, ctx.array(points))
}

/// (string/from-codepoints codepoints) → string
///
/// `char::from_u32` decides what a scalar value is, so no string this builds
/// holds a surrogate.
pub(crate) fn prim_string_from_codepoints(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let Some(points) = args[0].array_to_vec() else {
        return type_error!(ctx, args[0], "string/from-codepoints", "array or @array");
    };
    let mut s = String::with_capacity(points.len());
    for (i, point) in points.iter().enumerate() {
        let Some(n) = point.as_int() else {
            return (
                SIG_ERROR,
                ctx.error(
                    "type-error",
                    format!(
                        "string/from-codepoints: expected integer, got {} at position {}",
                        point.type_name(),
                        i
                    ),
                ),
            );
        };
        match u32::try_from(n).ok().and_then(char::from_u32) {
            Some(c) => s.push(c),
            None => {
                return (
                    SIG_ERROR,
                    ctx.error(
                        "argument-error",
                        format!(
                            "string/from-codepoints: element {} is no Unicode scalar value: {}",
                            i, n
                        ),
                    ),
                )
            }
        }
    }
    (SIG_OK, ctx.string(s))
}

/// (string/break-ranges class) → array of [lo hi] arrays
pub(crate) fn prim_string_break_ranges(
    ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let Some(hash) = args[0].keyword_hash() else {
        return type_error!(ctx, args[0], "string/break-ranges", "keyword");
    };
    let named = BreakClass::ALL
        .iter()
        .copied()
        .find(|class| keyword_hash(class.name()) == hash);
    let Some(class) = named else {
        let classes: Vec<String> = BreakClass::ALL
            .iter()
            .map(|class| format!(":{}", class.name()))
            .collect();
        let given = match ctx.keyword_spelling(args[0]) {
            Some(spelling) => format!(":{}", spelling),
            None => "that keyword".to_string(),
        };
        return (
            SIG_ERROR,
            ctx.error(
                "argument-error",
                format!(
                    "string/break-ranges: {} names no break class; the classes are {}",
                    given,
                    classes.join(", ")
                ),
            ),
        );
    };
    let ranges: Vec<Value> = break_ranges(class, ctx.unicode_generation())
        .iter()
        .map(|range| {
            ctx.array(vec![
                Value::int(range.lo() as i64),
                Value::int(range.hi() as i64),
            ])
        })
        .collect();
    (SIG_OK, ctx.array(ranges))
}

primitive! {
    "string/codepoints" => prim_string_codepoints {
        ret: RetType::Array,
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Return the Unicode scalar values of a string or @string, in order, as an array of integers. One grapheme cluster can hold several. The inverse of string/from-codepoints.",
        params: &["s"],
        category: "string",
        example: "(string/codepoints \"aé\") #=> [97 233]",
        effect: RegionEffect::Fresh,
    }
    "string/from-codepoints" => prim_string_from_codepoints {
        ret: RetType::String,
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Return the string of an array or @array of Unicode scalar values. A surrogate, a negative integer or an integer above 0x10FFFF raises :argument-error.",
        params: &["codepoints"],
        category: "string",
        example: "(string/from-codepoints [104 105]) #=> \"hi\"",
        effect: RegionEffect::Fresh,
    }
    "string/break-ranges" => prim_string_break_ranges {
        ret: RetType::Array,
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Return the code points of one UAX #29 break class under the VM's Unicode generation, as an ascending array of [lo hi] arrays, both ends included. The classes are :cr :lf :control :extend :zwj :spacing-mark :prepend :regional-indicator :l :v :t :lv :lvt :extended-pictographic :incb-consonant and :other, which share no code point, and :incb-linker and :incb-extend, which lie over them.",
        params: &["class"],
        category: "string",
        example: "(string/break-ranges :regional-indicator) #=> [[127462 127487]]",
        effect: RegionEffect::Fresh,
    }
}
