// audited: 2026-12-06
//! The %-intrinsics as natives: each op's value-position face, and the funnel natives the storing ops lower to.
//!
//! docs/intrinsics.md
//!
//! Each %-intrinsic is a real `NativeFn`, the op's value-position face: a bare
//! `%add` passed to a HOF or called through a binding checks its arguments here
//! and answers `(SIG_ERROR, ctx.error(...))` on a mismatch. So each declares
//! `Signal::errors()`, unless its op is total. The ops that
//! `IntrinsicOp::routes_native_funnel()` names are also the natives every
//! call-position use lowers to, and the analyzer reads such a site as silent,
//! since the contract gate proves it. The other ops lower to an opcode in call
//! position, and reach these functions only as values.

use crate::arithmetic;
use crate::primitives::ctx::NativeCtx;
use crate::primitives::def::{RegionEffect, RetType};
use crate::primitives::spec::{Kind, Mode, Place, Spec};
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_ERROR, SIG_OK};
use crate::value::types::Arity;
use crate::value::Value;

mod data;
mod num;
pub(crate) use data::*;
use num::*;

// The `%pop` @array intrinsic uses the local @array-only `prim_pop` (data.rs).
// `%pop-string`/`%pop-bytes` need the type-dispatching body (the @string grapheme /
// @bytes int arms), which is `array::prim_pop` (→ `seq_pop`); their contract
// restricts arg0 so only the intended arm runs.
use crate::primitives::array::prim_pop as prim_pop_seq;

// ── Helpers ─────────────────────────────────────────────────────────

fn type_err(name: &str, expected: &str, got: &Value, ctx: &mut NativeCtx) -> (SignalBits, Value) {
    (
        SIG_ERROR,
        ctx.error(
            "type-error",
            format!("{}: expected {}, got {}", name, expected, got.type_name()),
        ),
    )
}

fn type_err2(
    name: &str,
    expected: &str,
    a: &Value,
    b: &Value,
    ctx: &mut NativeCtx,
) -> (SignalBits, Value) {
    (
        SIG_ERROR,
        ctx.error(
            "type-error",
            format!(
                "{}: expected {}, got {} and {}",
                name,
                expected,
                a.type_name(),
                b.type_name()
            ),
        ),
    )
}

// ── Registration table ──────────────────────────────────────────────
//
// A monomorphic twin runs its polymorphic op's body, and its precise `RetType` is
// what it adds. Its effect stays `Funnel`: the same NativeFn serves a call
// through its value, where no proof pins the input's mutability.

primitive! {
    "%add" => prim_add {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Add two numbers",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%sub" => prim_sub {
        signal: Signal::errors(),
        arity: Arity::Range(1, 2),
        doc: "Subtract or negate",
        params: &["a", "b?"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%mul" => prim_mul {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Multiply two numbers",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%div" => prim_div {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Divide two numbers",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%rem" => prim_rem {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Remainder (sign follows dividend)",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%mod" => prim_mod {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Floored modulus (sign follows divisor)",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%eq" => prim_eq {
        arity: Arity::Exact(2),
        doc: "Equality",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%ne" => prim_ne {
        arity: Arity::Exact(2),
        doc: "Not equal",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%lt" => prim_lt {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Less than",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%gt" => prim_gt {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Greater than",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%le" => prim_le {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Less than or equal",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%ge" => prim_ge {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Greater than or equal",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%not" => prim_not {
        arity: Arity::Exact(1),
        doc: "Logical not",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%int" => prim_int {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Convert to integer",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%float" => prim_float {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Convert to float",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%pair" => prim_pair {
        arity: Arity::Exact(2),
        doc: "Construct a pair",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Fresh,
        spec: Some(Spec::fixed(&[Mode::Returned, Mode::Returned], Kind::Fresh)),
    }
    "%first" => prim_first {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "First of pair",
        params: &["p"],
        category: "intrinsic",
        effect: RegionEffect::PassThrough,
        spec: Some(Spec::fixed(&[Mode::Returned], Kind::Alias)),
    }
    "%rest" => prim_rest {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Rest of pair",
        params: &["p"],
        category: "intrinsic",
        effect: RegionEffect::PassThrough,
    }
    "%bit-and" => prim_bit_and {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Bitwise AND",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%bit-or" => prim_bit_or {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Bitwise OR",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%bit-xor" => prim_bit_xor {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Bitwise XOR",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%bit-not" => prim_bit_not {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Bitwise complement",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%shl" => prim_shl {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Shift left",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%shr" => prim_shr {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Shift right",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%nil?" => prim_nil_q {
        arity: Arity::Exact(1),
        doc: "Is nil?",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%empty?" => prim_empty_q {
        arity: Arity::Exact(1),
        doc: "Is empty list?",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%bool?" => prim_bool_q {
        arity: Arity::Exact(1),
        doc: "Is boolean?",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%int?" => prim_int_q {
        arity: Arity::Exact(1),
        doc: "Is integer?",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%float?" => prim_float_q {
        arity: Arity::Exact(1),
        doc: "Is float?",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%string?" => prim_string_q {
        arity: Arity::Exact(1),
        doc: "Is string?",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%keyword?" => prim_keyword_q {
        arity: Arity::Exact(1),
        doc: "Is keyword?",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%symbol?" => prim_symbol_q {
        arity: Arity::Exact(1),
        doc: "Is symbol?",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%pair?" => prim_pair_q {
        arity: Arity::Exact(1),
        doc: "Is pair?",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%array?" => prim_array_q {
        arity: Arity::Exact(1),
        doc: "Is array?",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%struct?" => prim_struct_q {
        arity: Arity::Exact(1),
        doc: "Is struct?",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%set?" => prim_set_q {
        arity: Arity::Exact(1),
        doc: "Is set?",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%bytes?" => prim_bytes_q {
        arity: Arity::Exact(1),
        doc: "Is bytes?",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%box?" => prim_box_q {
        arity: Arity::Exact(1),
        doc: "Is box?",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%closure?" => prim_closure_q {
        arity: Arity::Exact(1),
        doc: "Is closure?",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%fiber?" => prim_fiber_q {
        arity: Arity::Exact(1),
        doc: "Is fiber?",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%type-of" => prim_type_of {
        arity: Arity::Exact(1),
        doc: "Type as keyword",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%length" => prim_length {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Polymorphic length",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%get" => prim_get {
        signal: Signal::errors(),
        arity: Arity::Range(2, 3),
        doc: "Indexed/keyed access",
        params: &["coll", "key"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
    }
    "%put" => prim_put {
        signal: Signal::errors(),
        // Result is the same container type as arg0: the immutable path returns
        // a fresh copy of that type, the mutable path returns the container. This
        // lets a nested `(%get (%put s k v) …)` prove its operand.
        ret: RetType::FirstArg,
        arity: Arity::Range(2, 3),
        doc: "Assoc/set element",
        params: &["coll", "key", "val"],
        category: "intrinsic",
        // Funnel, not Mixed: the mutable-path store goes through the
        // arena funnels (struct_put/set_at/set_add — runtime-counted);
        // the immutable path returns a fresh alloc-scan-counted copy.
        // The result is genuinely mixed (fresh copy vs container), but
        // no store is uncounted, so no clique edges.
        effect: RegionEffect::Funnel,
    }
    "%put-struct" => prim_put {
        signal: Signal::errors(),
        arity: Arity::Exact(3),
        doc: "Assoc into an immutable struct, returning a fresh struct (monomorphic immutable struct put)",
        params: &["coll", "key", "val"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
        ret: RetType::Struct,
    }
    "%put-struct-mut" => prim_put {
        signal: Signal::errors(),
        arity: Arity::Exact(3),
        doc: "Assoc into a mutable @struct in place, returning it (monomorphic @struct put)",
        params: &["coll", "key", "val"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
        ret: RetType::MutableStruct,
    }
    "%put-array" => prim_put {
        signal: Signal::errors(),
        arity: Arity::Exact(3),
        doc: "Set an index in an immutable array, returning a fresh array (monomorphic immutable array put)",
        params: &["coll", "key", "val"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
        ret: RetType::Array,
    }
    "%put-array-mut" => prim_put {
        signal: Signal::errors(),
        arity: Arity::Exact(3),
        doc: "Set an index in a mutable @array in place, returning it (monomorphic @array put)",
        params: &["coll", "key", "val"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
        ret: RetType::MutableArray,
    }
    // The set add twins run `sets::prim_add`, through `prim_add_set`.
    "%add-set" => prim_add_set {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Add to an immutable set, returning a fresh set (monomorphic immutable set add)",
        params: &["set", "value"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
        ret: RetType::Set,
    }
    "%add-set-mut" => prim_add_set {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Add to a mutable @set in place, returning it (monomorphic @set add)",
        params: &["set", "value"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
        ret: RetType::MutableSet,
    }
    "%del" => prim_del {
        signal: Signal::errors(),
        // Same container type as arg0 (fresh copy immutable, container mutable).
        ret: RetType::FirstArg,
        arity: Arity::Exact(2),
        doc: "Dissoc/delete key",
        params: &["coll", "key"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
    }
    // The del twins run `prim_del`, which dispatches struct or set, and mutable
    // or immutable, on the container it is given.
    "%del-struct" => prim_del {
        signal: Signal::errors(),
        ret: RetType::Struct,
        arity: Arity::Exact(2),
        doc: "Delete a key from an immutable struct, returning a fresh struct (monomorphic immutable struct del)",
        params: &["coll", "key"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
    }
    "%del-struct-mut" => prim_del {
        signal: Signal::errors(),
        ret: RetType::MutableStruct,
        arity: Arity::Exact(2),
        doc: "Delete a key from a mutable @struct in place, returning it (monomorphic @struct del)",
        params: &["coll", "key"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
    }
    "%del-set" => prim_del {
        signal: Signal::errors(),
        ret: RetType::Set,
        arity: Arity::Exact(2),
        doc: "Delete an element from an immutable set, returning a fresh set (monomorphic immutable set del)",
        params: &["coll", "value"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
    }
    "%del-set-mut" => prim_del {
        signal: Signal::errors(),
        ret: RetType::MutableSet,
        arity: Arity::Exact(2),
        doc: "Delete an element from a mutable @set in place, returning it (monomorphic @set del)",
        params: &["coll", "value"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
    }
    "%has?" => prim_has {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Key/element exists?",
        params: &["coll", "key"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
    "%array-push" => prim_push {
        signal: Signal::errors(),
        // Same array type as arg0 (fresh copy immutable, container mutable).
        ret: RetType::FirstArg,
        arity: Arity::Exact(2),
        doc: "Append element",
        params: &["arr", "val"],
        category: "intrinsic",
        // Funnel: the @array store goes through the arena push funnel
        // (runtime-counted); the immutable path returns a fresh copy.
        effect: RegionEffect::Funnel,
    }
    // The array push twins each take one mutability, in the contract and in the
    // body, so the signature each declares holds on every path. Their effect is
    // `%array-push`'s: docs/impl/conformance.md freezes the inference that reads it.
    "%push-array" => prim_push_array {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Append to an immutable array, returning a fresh array (monomorphic immutable array-push)",
        params: &["arr", "val"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
        ret: RetType::Array,
        spec: Some(Spec::fixed(
            &[Mode::Returned, Mode::Stored(Place::Result)],
            Kind::Fresh,
        )),
    }
    "%push-array-mut" => prim_push_array_mut {
        signal: Signal::errors(),
        arity: Arity::Exact(2),
        doc: "Append to a mutable @array in place, returning it (monomorphic @array push)",
        params: &["arr", "val"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
        ret: RetType::MutableArray,
        spec: Some(Spec::fixed(
            &[Mode::Returned, Mode::Stored(Place::Param(0))],
            Kind::Itself(0),
        )),
    }
    "%pop" => prim_pop {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Remove/return last element",
        params: &["arr"],
        category: "intrinsic",
        // PassThrough: the result lives in the popped element's region, not the
        // call's own. moves_out: that element is REMOVED from the @array, so its
        // pass-through retain is taken in-body BEFORE the container's reference is
        // released (dispatch skips its own — see `moves_out`).
        effect: RegionEffect::PassThrough,
        moves_out: true,
    }
    // The @string and @bytes pop twins run `seq_pop`, through `array::prim_pop`. Their result
    // is fresh, a grapheme string or an immediate byte, so they are `Funnel`, not
    // `%pop`'s `PassThrough`: a fresh result keeps its tail ReturnValue retain.
    // `moves_out` still holds; dispatch skips its own pass-through retain, which
    // is a no-op on a fresh result.
    "%pop-string" => prim_pop_seq {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Remove and return the last grapheme from a mutable @string in place (monomorphic @string pop)",
        params: &["s"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
        moves_out: true,
    }
    "%pop-bytes" => prim_pop_seq {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "Remove and return the last byte (as an int) from a mutable @bytes in place (monomorphic @bytes pop)",
        params: &["b"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
        moves_out: true,
    }
    "%string-push" => prim_string_push {
        signal: Signal::errors(),
        // Same string type as arg0: @string appends in place (@string result),
        // immutable string returns a fresh string of the same type.
        ret: RetType::FirstArg,
        arity: Arity::Exact(2),
        doc: "Append string to string/@string",
        params: &["s", "val"],
        category: "intrinsic",
        // Funnel, not PassThrough: like %put/%array-push this is
        // conditionally allocating — the @string path appends in place
        // (pass-through), the immutable string path returns a FRESH copy in
        // this call's own region. Declaring PassThrough would trip the
        // dispatch_native_call declaration oracle on the immutable case,
        // since the op routes as a real native Call.
        effect: RegionEffect::Funnel,
    }
    // The @string push twin. Its `MutableString` RetType marks it a `-mut`
    // pass-through, so the `push` wrapper's `:@string` arm reaches the container
    // compensation, as the @array, @struct and @set `-mut` arms do.
    "%string-push-mut" => prim_string_push {
        signal: Signal::errors(),
        ret: RetType::MutableString,
        arity: Arity::Exact(2),
        doc: "Append a string to a mutable @string in place, returning it (monomorphic @string push)",
        params: &["s", "val"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
    }
    "%bytes-push" => prim_bytes_push {
        signal: Signal::errors(),
        // Same bytes type as arg0 (fresh copy immutable, container mutable).
        ret: RetType::FirstArg,
        arity: Arity::Exact(2),
        doc: "Append a byte (integer) or all bytes of a bytes value to bytes/@bytes",
        params: &["b", "val"],
        category: "intrinsic",
        // Funnel, not PassThrough: @bytes appends in place (pass-through),
        // the immutable bytes path returns a FRESH copy — same conditional
        // allocation as %string-push/%put.
        effect: RegionEffect::Funnel,
    }
    // Each takes one mutability, in its contract and in its body, as the
    // array push twins do, so its result is a fresh copy on every path. A
    // fresh mutable result borrows nothing, so %thaw stores its operand into it.
    "%freeze" => prim_freeze {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "A fresh immutable copy of a mutable container",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
        spec: Some(Spec::fixed(&[Mode::Returned], Kind::Fresh)),
    }
    "%thaw" => prim_thaw {
        signal: Signal::errors(),
        arity: Arity::Exact(1),
        doc: "A fresh mutable copy of an immutable container",
        params: &["x"],
        category: "intrinsic",
        effect: RegionEffect::Funnel,
        spec: Some(Spec::fixed(&[Mode::Stored(Place::Result)], Kind::Fresh).mutable()),
    }
    "%identical?" => prim_identical {
        arity: Arity::Exact(2),
        doc: "Pointer identity",
        params: &["a", "b"],
        category: "intrinsic",
        effect: RegionEffect::Immediate,
    }
}

#[cfg(test)]
mod tests;
