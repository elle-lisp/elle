// audited: 2026-12-07
//! Unit tests for the page cache's growth: a refusal, then a fresh map of its class, grows the budget, and decay shrinks it.
//!
//! docs/impl/region/pagecache.md

use super::budget::{claim_all, fresh, give_all, give_back};
use super::decay::churn_until;
use super::*;

/// A pool whose budget starts at `floor` base pages and grows to `ceiling`.
fn growing(floor: usize, ceiling: usize) -> PagePool {
    PagePool::growing(base_page(), floor * base_page()..=ceiling * base_page())
}

/// One pass of a program that keeps `n` small values alive together and then
/// frees them. Answers the pages the pass mapped fresh.
fn pass(pool: &mut PagePool, n: usize) -> u64 {
    let before = fresh(pool);
    let held = claim_all(pool, &vec![1; n]);
    give_all(pool, held);
    fresh(pool) - before
}

#[test]
fn a_refusal_then_a_fresh_map_grows_the_budget() {
    // The counter-factual: a fixed budget of four pages refuses two of six
    // pages at the end of every pass, and the next pass maps them fresh.
    let mut pool = growing(4, 16);
    assert_eq!(pass(&mut pool, 6), 6);
    assert_eq!(
        pass(&mut pool, 6),
        2,
        "the pass after the refusals did not map the two refused pages fresh",
    );
    assert_eq!(
        pool.budget(),
        6 * base_page(),
        "two fresh maps of an owed class did not grow the budget by two pages",
    );
    assert_eq!(pass(&mut pool, 6), 0, "a grown budget still refused a page");
}

#[test]
fn a_refusal_alone_grows_nothing() {
    // Two base pages are refused and never claimed again. The program then
    // maps pages of another class, which no refusal owed.
    let mut pool = growing(4, 16);
    pass(&mut pool, 6);
    let pairs = claim_all(&mut pool, &[2, 2]);
    give_all(&mut pool, pairs);
    assert_eq!(
        pool.budget(),
        4 * base_page(),
        "the budget grew without a fresh map of a class it refused",
    );
}

#[test]
fn growth_stops_at_the_ceiling() {
    let mut pool = growing(4, 6);
    for _ in 0..4 {
        pass(&mut pool, 10);
    }
    assert_eq!(
        pool.budget(),
        6 * base_page(),
        "the budget passed its ceiling"
    );
    assert_eq!(
        pass(&mut pool, 10),
        4,
        "a budget at its ceiling kept pages past it",
    );
}

#[test]
fn decay_above_the_floor_returns_the_budget_to_the_floor() {
    // A phase keeps eight small values alive together, and the budget grows
    // to hold their pages. The program then claims one page at a time, and
    // seven cached pages sit unclaimed.
    //
    // The counter-factual: decay only after a refusal never runs here, since
    // a grown budget refuses nothing, and the pool holds the phase's pages
    // for the rest of the run.
    let mut pool = growing(4, 16);
    pass(&mut pool, 8);
    pass(&mut pool, 8);
    assert_eq!(pool.budget(), 8 * base_page());
    let interval = pool.decay_interval();
    churn_until(&mut pool, 1, 3 * interval);
    assert_eq!(
        pool.budget(),
        4 * base_page(),
        "decay above the floor did not return the budget to the floor",
    );
    assert_eq!(pool.cached_bytes(), base_page());
}

#[test]
fn a_pass_that_reaches_every_cached_page_keeps_them() {
    // Each pass keeps twice the floor's worth of base pages alive, and makes
    // and frees two transient values for each one it keeps, as a filter over
    // a string does. A pass spans three claims per cached page.
    //
    // The counter-factual: an interval of 1024 claims ends before the pass
    // reaches most cached pages, decay unmaps them as stale, and every pass
    // maps most of its pages fresh again.
    let mut pool = PagePool::growing(base_page(), 4 << 20..=64 << 20);
    let n = 2 * (4 << 20) / base_page();
    let walk = |pool: &mut PagePool| -> u64 {
        let before = fresh(pool);
        let mut held = Vec::new();
        for _ in 0..n {
            held.push(pool.claim(base_page()));
            for _ in 0..2 {
                let transient = pool.claim(base_page());
                give_back(pool, transient);
            }
        }
        give_all(pool, held);
        fresh(pool) - before
    };
    for _ in 0..4 {
        walk(&mut pool);
    }
    let mapped = walk(&mut pool);
    assert!(
        mapped < n as u64 / 64,
        "a pass mapped {mapped} of its {n} kept pages fresh after the budget grew",
    );
}
