// audited: 2026-11-30
//! Two captures of one value: the closure that holds both adopts their region once.
//!
//! docs/impl/region/capturealias.md

use super::*;

/// `b` is bound to `a`, so both captures hold one array, and the inference gives its
/// region one adopt edge. The closure's construction emits one `AdoptRegion`.
///
/// Counter-factual: an adopt per capture emits two, and the second adopts a region
/// the first already made owned, which a debug build refuses.
#[test]
fn two_captures_of_one_value_emit_one_adopt() {
    let module = compile_to_lir(
        "(begin (let [a (@array) b a] \
                  ((fn [] (begin (%array-push a 1) (length b))))) \
                nil)",
    );
    assert_eq!(
        count_adopt_regions(&module),
        1,
        "the closure adopts the region its two captures share once",
    );
}
