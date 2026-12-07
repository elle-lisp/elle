// audited: 2026-12-07
//! Pins the page pool's budget flags: the floor, the ceiling and its default.
//!
//! docs/impl/region/pagecache.md

use super::*;

const MIB: usize = 1 << 20;

#[test]
fn an_unset_ceiling_is_64_mib_or_a_larger_floor() {
    // The counter-factual: a fixed 64 MiB default would make a floor of
    // 128 MiB an error for a program that never named a ceiling.
    assert_eq!(
        parse_args(&[]).unwrap().page_pool_budget(),
        4 * MIB..=64 * MIB
    );
    let floor = format!("--page-pool-max={}", 128 * MIB);
    assert_eq!(
        parse_args(&[&floor]).unwrap().page_pool_budget(),
        128 * MIB..=128 * MIB,
    );
}

#[test]
fn a_ceiling_sets_the_most_the_budget_grows_to() {
    let ceiling = format!("--page-pool-ceiling={}", 16 * MIB);
    assert_eq!(
        parse_args(&[&ceiling]).unwrap().page_pool_budget(),
        4 * MIB..=16 * MIB,
    );
}

#[test]
fn a_ceiling_below_the_floor_is_rejected_in_either_order() {
    let floor = format!("--page-pool-max={}", 8 * MIB);
    let ceiling = format!("--page-pool-ceiling={}", 4 * MIB);
    for args in [[&floor, &ceiling], [&ceiling, &floor]] {
        let err = parse_args(&[args[0], args[1]]).unwrap_err();
        assert!(
            err.contains("--page-pool-ceiling") && !err.contains("unknown option"),
            "the rejection must name the ceiling it refused, got {err:?}",
        );
    }
}
