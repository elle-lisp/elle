// audited: 2026-12-07
//! Unit tests for the page cache's decay: after a release finds no room, the pages no claim reached leave the budget.
//!
//! docs/impl/region/pagecache.md

use super::budget::{claim_all, fresh, give_all, give_back, holds};
use super::*;

/// Claim and release a page `n` base pages long until the pool has counted
/// `claims`.
pub(super) fn churn_until(pool: &mut PagePool, n: usize, claims: u64) {
    while pool.counters().claims() < claims {
        let page = pool.claim(n * base_page());
        give_back(pool, page);
    }
}

#[test]
fn decay_unmaps_the_pages_no_claim_reached_in_an_interval() {
    // Three base pages and a four-page page sit in a budget of eight base
    // pages, and every claim after them takes the newest base page and gives
    // it back. The other two base pages and the four-page page are stale. The
    // first interval holds them all, because they arrived during it. In the
    // second, a two-page page finds no room.
    let mut pool = PagePool::new(base_page(), 8 * base_page());
    let interval = pool.decay_interval();
    let mut pages = claim_all(&mut pool, &[1, 1, 1, 4, 2]);
    let pair = pages.pop().unwrap();
    give_all(&mut pool, pages);
    churn_until(&mut pool, 1, interval);
    give_back(&mut pool, pair);
    churn_until(&mut pool, 1, 2 * interval - 1);
    assert_eq!(
        pool.cached_bytes(),
        7 * base_page(),
        "decay unmapped a page before it sat through a whole interval",
    );
    churn_until(&mut pool, 1, 2 * interval);
    assert_eq!(
        pool.cached_bytes(),
        base_page(),
        "decay kept a stale page, or unmapped the one the claims reached",
    );
    assert!(!holds(&mut pool, 4), "decay kept the stale four-page page");
}

#[test]
fn an_interval_with_no_refused_release_unmaps_nothing() {
    // The same stale pages, on a budget no release fills. The counter-factual:
    // decay at every interval unmaps the pages a program's next phase claims,
    // and a compile maps several times the pages it maps with no decay.
    let mut pool = PagePool::default();
    let interval = pool.decay_interval();
    let pages = claim_all(&mut pool, &[1, 1, 1, 4]);
    give_all(&mut pool, pages);
    churn_until(&mut pool, 1, 3 * interval);
    assert_eq!(
        pool.cached_bytes(),
        7 * base_page(),
        "decay unmapped pages in an interval that refused no release",
    );
}

#[test]
fn decay_after_an_eviction_unmaps_only_the_pages_left() {
    // The trap: an eviction takes a page that the interval counted as stale.
    // Decay must then unmap what is left of the class, and must not count the
    // eviction as a claim. A page longer than the budget ticks the claim
    // count and touches no list.
    let mut pool = PagePool::new(base_page(), 8 * base_page());
    let interval = pool.decay_interval();
    let base = claim_all(&mut pool, &[1; 9]);
    let large = pool.claim(4 * base_page());
    give_back(&mut pool, large);
    let mut base = base.into_iter();
    give_all(&mut pool, base.by_ref().take(4).collect());
    churn_until(&mut pool, 16, interval);
    give_all(&mut pool, base.collect());
    assert!(
        !holds(&mut pool, 4),
        "the debt did not evict the four-page page"
    );
    assert_eq!(pool.cached_bytes(), 5 * base_page());
    churn_until(&mut pool, 16, 2 * interval);
    assert_eq!(
        pool.cached_bytes(),
        base_page(),
        "decay did not unmap exactly the four base pages that sat through the interval",
    );
}

#[test]
fn a_stale_burst_cannot_lock_a_larger_page_out() {
    // A burst of small values dies and fills the budget with base pages that
    // no claim takes again. A region page two base pages long then dies on
    // every pass. No release may evict a smaller class, so without decay
    // that page maps fresh on every pass for the rest of the run.
    let mut pool = PagePool::default();
    let burst = claim_all(&mut pool, &vec![1; 4 * 1024 * 1024 / base_page()]);
    give_all(&mut pool, burst);
    let interval = pool.decay_interval();
    while pool.counters().claims() < 3 * interval {
        let page = pool.claim(2 * base_page());
        give_back(&mut pool, page);
    }
    let before = fresh(&pool);
    let page = pool.claim(2 * base_page());
    assert_eq!(
        fresh(&pool),
        before,
        "two intervals after the burst, the two-page page still maps fresh",
    );
    give_back(&mut pool, page);
}

#[test]
fn small_values_recycle_after_a_large_region_dies() {
    // An 8 MiB region dies and gives its pages back smallest first, as a
    // region's teardown does. A hundred small values then live together on
    // every pass. The cold pages must leave the budget, or every pass maps a
    // hundred base pages fresh.
    let mut pool = PagePool::default();
    let mut lengths = Vec::new();
    let (mut next, mut held) = (base_page(), 0);
    while held < 8 << 20 {
        lengths.push(next / base_page());
        held += next;
        next = (next * 2).min(4 << 20);
    }
    let region = claim_all(&mut pool, &lengths);
    give_all(&mut pool, region);
    let interval = pool.decay_interval();
    while pool.counters().claims() < 2 * interval {
        let small = claim_all(&mut pool, &[1; 100]);
        give_all(&mut pool, small);
    }
    let before = fresh(&pool);
    let small = claim_all(&mut pool, &[1; 100]);
    give_all(&mut pool, small);
    assert_eq!(
        fresh(&pool) - before,
        0,
        "small values still map fresh after the large region's pages went cold",
    );
}
