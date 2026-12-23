// audited: 2026-12-21
//! The equality and order primitives: numeric-aware `=`, coercion-free `identical?`, `compare` and `hash`.
//!
//! docs/types.md

use crate::arithmetic::values_eq;
use crate::primitives::def::RegionEffect;
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_OK};
use crate::value::repr::eq::{eq_with, Relation};
use crate::value::types::Arity;
use crate::value::Value;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// Equality comparison — numeric-aware and chained.
/// If both values are numbers, compares numerically (int 1 == float 1.0).
/// Otherwise, uses structural equality (PartialEq).
/// Chained: (= a b c) means all pairs are equal.
pub(crate) fn prim_eq(
    _ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    for i in 0..args.len() - 1 {
        if !values_eq(&args[i], &args[i + 1]) {
            return (SIG_OK, Value::FALSE);
        }
    }
    (SIG_OK, Value::TRUE)
}

/// Structural equality with no coercion, between values of one type at every
/// depth: the `Identical` relation, which is narrower than `Value`'s
/// `PartialEq`. The `%identical?` intrinsic is the pointer-identity test.
pub(crate) fn prim_identical(
    _ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let same = eq_with(&args[0], &args[1], Relation::Identical);
    (SIG_OK, Value::bool(same))
}

/// Three-way comparison under the one order of all values (docs/types.md):
/// `Value`'s `Ord`, the order `sort`, sets and struct keys use.
pub(crate) fn prim_compare(
    _ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let n = match args[0].cmp(&args[1]) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    };
    (SIG_OK, Value::int(n))
}

/// Hash any value to an integer using DefaultHasher.
pub(crate) fn prim_hash(
    _ctx: &mut crate::primitives::ctx::NativeCtx<'_>,
    args: &[Value],
) -> (SignalBits, Value) {
    let mut hasher = DefaultHasher::new();
    args[0].hash(&mut hasher);
    (SIG_OK, Value::int(hasher.finish() as i64))
}

// Declarative primitive definitions for comparison functions.
primitive! {
    "=" => prim_eq {
        signal: Signal::errors(),
        arity: Arity::AtLeast(2),
        doc: "Test equality of values. Numeric-aware at every depth: (= 1 1.0) and (= [1] [1.0]) are true; IEEE NaN is never equal, even inside collections. Chained: (= a b c) means all are equal.",
        params: &["a", "b"],
        category: "comparison",
        example: "(= 1 1) #=> true\n(= 1 1.0) #=> true\n(= 1 2 1) #=> false",
        aliases: &["eq?"],
        effect: RegionEffect::Immediate,
    }
    "identical?" => prim_identical {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Test equality with no coercion. Values of the same type with equal contents are identical, even two separate allocations; floats compare by bit pattern, so NaN is identical to NaN. A mutable collection is not identical to its immutable twin, at any depth. (identical? 1 1.0) is false. For pointer identity use %identical?.",
        params: &["a", "b"],
        category: "comparison",
        example: "(identical? 1 1) #=> true\n(identical? 1 1.0) #=> false\n(identical? @[1] @[1]) #=> true\n(identical? [1] @[1]) #=> false",
        effect: RegionEffect::Immediate,
    }
    "compare" => prim_compare {
        arity: Arity::Exact(2),
        doc: "Compare two values under the one order of all values, the order sort, sets and struct keys use. Returns -1, 0 or 1. Values of two kinds order by kind; 0 means the two are the same key, so (compare 1 1.0) and (compare [1] @[1]) are 0, and -0.0 orders before 0.0. See docs/types.md.",
        params: &["a", "b"],
        category: "comparison",
        example: "(compare 1 2) #=> -1\n(compare [1 2] [1 2]) #=> 0\n(compare \"b\" \"a\") #=> 1",
        effect: RegionEffect::Immediate,
    }
    "hash" => prim_hash {
        signal: Signal::ambient(),
        arity: Arity::Exact(1),
        doc: "Hash any value to an integer. Two values that are the same key hash alike: 1 and 1.0 share a hash, and so do [1] and @[1]. -0.0 and 0.0 do not.",
        params: &["value"],
        category: "comparison",
        example: "(hash 42) #=> <integer>\n(= (hash :foo) (hash :foo)) #=> true",
        effect: RegionEffect::Immediate,
    }
}
