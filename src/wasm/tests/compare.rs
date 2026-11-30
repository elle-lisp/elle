// audited: 2026-11-29
//! An equality `Compare` reads both words of a value: two values with equal payloads and different tags differ.
//!
//! docs/impl/wasm.md
//!
//! `false` and `true` both carry payload 0, and so do `nil` and the integer 0.
//! A compare that reads the payloads alone makes each pair equal, so a literal
//! pattern, which lowers to `Compare { op: Eq }`, matches the wrong arm. The
//! expected text is the interpreter's answer for the same source. One source
//! holds every case, because each full-module evaluation compiles the stdlib.

use super::*;

#[test]
fn wasm_full_literal_patterns_read_the_tag() {
    assert_eq!(
        eval_with_stdlib(
            "[(match false true 1 false 2)
              (match nil false 1 nil 2)
              (match 0 false 1 nil 2 0 3)
              (match true false 1 true 2)]"
        ),
        "[2 2 3 2]",
        "each value matches only the literal of its own tag under --wasm=full"
    );
}
