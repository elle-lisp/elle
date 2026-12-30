// audited: 2026-12-30
//! Loop stores release their values when a second binding can return the same value.
//!
//! docs/impl/region/bindings.md

use super::census::{residue_after_teardown, HandOff};
use super::Runtime;

const SEARCH: &str = "
    (defn s [n]
      (var failure nil)
      (let [@previous nil @k 0]
        (while (< k n)
          (let [c @[k]]
            (assign previous c)
            (assign k (+ k 1))
            (when (> k 100) (assign failure c)))))
      failure)
";

#[test]
fn loop_stores_leave_no_residue_when_return_store_is_skipped() {
    // Without the optional store, the analysis sees no path from the array to the return.
    let src = format!("{SEARCH}(s 5)");
    assert_eq!(
        residue_after_teardown(Runtime::from_source(), &src, HandOff::Release),
        0,
        "loop values survived teardown even though the return store never ran",
    );
}

#[test]
fn loop_stores_preserve_the_value_held_by_the_return_binding() {
    let search = SEARCH.replace("(> k 100)", "(= k 2)");
    let src =
        format!("{search}(assert (= ((s 5) 0) 1) \"The stored value survives later overwrites.\")");
    assert_eq!(
        residue_after_teardown(Runtime::from_source(), &src, HandOff::Release),
        0,
        "loop values survived teardown after the return store ran",
    );
}
