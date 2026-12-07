// audited: 2026-12-07
//! Unit tests for the page cache's budget: what a full cache refuses, and the debt that evicts a larger page.
//!
//! docs/impl/region/pagecache.md

use super::*;

/// Claim one page of each length, in base pages.
pub(super) fn claim_all(pool: &mut PagePool, lengths: &[usize]) -> Vec<MmapPage> {
    lengths
        .iter()
        .map(|n| pool.claim(n * base_page()))
        .collect()
}

/// Release `page` to `pool` with every byte dirty.
pub(super) fn give_back(pool: &mut PagePool, page: MmapPage) {
    let dirty = all_of(&page);
    pool.release(page, dirty);
}

/// Release every page, in order.
pub(super) fn give_all(pool: &mut PagePool, pages: Vec<MmapPage>) {
    for page in pages {
        give_back(pool, page);
    }
}

/// Whether the cache holds a page `n` base pages long.
pub(super) fn holds(pool: &mut PagePool, n: usize) -> bool {
    pool.peek_cached(n * base_page()).is_some()
}

/// The pages mapped fresh so far.
pub(super) fn fresh(pool: &PagePool) -> u64 {
    pool.counters().claims() - pool.counters().recycles()
}

#[test]
fn a_page_is_cached_up_to_the_whole_budget() {
    // The counter-factual: a share cap refuses a page of over a quarter of
    // the budget, so a page of the whole budget never recycles.
    let budget = 4 * base_page();
    let mut pool = PagePool::new(base_page(), budget);
    let pages = claim_all(&mut pool, &[8, 4]);
    give_all(&mut pool, pages);
    assert_eq!(
        pool.cached_bytes(),
        budget,
        "the cache did not keep exactly the page of the whole budget",
    );
    assert!(
        holds(&mut pool, 4),
        "a page of the whole budget was refused"
    );
}

#[test]
fn a_large_page_rebuilt_each_pass_recycles() {
    // A program that rebuilds a 3 MiB value on every pass claims one 4 MiB
    // page each time. On the default budget that page must come back from
    // the cache, not from a fresh mapping and a 4 MiB zero-fill.
    let mut pool = PagePool::default();
    for _ in 0..3 {
        let page = pool.claim(3 << 20);
        give_back(&mut pool, page);
    }
    assert_eq!(fresh(&pool), 1, "a rebuilt 4 MiB page mapped fresh again");
}

#[test]
fn a_full_cache_evicts_once_the_debt_covers_a_larger_page() {
    // A full budget of eight base pages: one four-page page and four base
    // pages. Each refused base page adds one page to the debt, and the fifth
    // release finds the debt covering the four-page page.
    //
    // The counter-factual: evicting at the first refusal unmaps a page the
    // program may claim on every pass, for one base page.
    let mut pool = PagePool::new(base_page(), 8 * base_page());
    let base = claim_all(&mut pool, &[1; 9]);
    let large = pool.claim(4 * base_page());
    give_back(&mut pool, large);
    let mut base = base.into_iter();
    give_all(&mut pool, base.by_ref().take(4).collect());
    assert_eq!(pool.cached_bytes(), 8 * base_page());
    for refused in 1..=4 {
        give_back(&mut pool, base.next().unwrap());
        assert!(
            holds(&mut pool, 4),
            "refusal {refused} evicted the four-page page before the debt covered it",
        );
        assert_eq!(pool.cached_bytes(), 8 * base_page());
    }
    give_back(&mut pool, base.next().unwrap());
    assert!(
        !holds(&mut pool, 4),
        "a debt of four pages did not evict the four-page page",
    );
    assert_eq!(
        pool.cached_bytes(),
        5 * base_page(),
        "the release that evicted did not keep its own page",
    );
}

#[test]
fn the_debt_evicts_the_largest_class_it_covers() {
    // A full budget of sixteen base pages: one page each of eight, four and
    // two base pages, and two base pages. Two refused four-page pages owe
    // eight pages, which covers all three larger classes of a base page.
    let mut pool = PagePool::new(base_page(), 16 * base_page());
    let held = claim_all(&mut pool, &[8, 4, 2, 1, 1, 4, 4, 1]);
    let mut held = held.into_iter();
    give_all(&mut pool, held.by_ref().take(5).collect());
    assert_eq!(pool.cached_bytes(), 16 * base_page());
    give_all(&mut pool, held.by_ref().take(2).collect());
    assert_eq!(
        pool.cached_bytes(),
        16 * base_page(),
        "a debt under eight pages evicted a page for a four-page release",
    );
    give_back(&mut pool, held.next().unwrap());
    assert!(
        !holds(&mut pool, 8),
        "the debt did not evict the largest class it covers",
    );
    assert!(
        holds(&mut pool, 4) && holds(&mut pool, 2),
        "the debt evicted a smaller class than the largest it covers",
    );
}

#[test]
fn a_refusal_adds_no_debt_while_no_larger_page_is_cached() {
    // A full budget of four base pages refuses ten more. No larger page is
    // cached, so no eviction could have made room. The counter-factual: a
    // debt of ten pages would evict the two-page page that arrives later.
    let mut pool = PagePool::new(base_page(), 4 * base_page());
    let held = claim_all(&mut pool, &[1; 14]);
    give_all(&mut pool, held);
    let out = claim_all(&mut pool, &[1, 1]);
    let pair = pool.claim(2 * base_page());
    give_back(&mut pool, pair);
    assert_eq!(pool.cached_bytes(), 4 * base_page());
    let mut out = out.into_iter();
    give_back(&mut pool, out.next().unwrap());
    assert!(
        holds(&mut pool, 2),
        "refusals made while no larger page was cached paid for evicting one",
    );
}

#[test]
fn a_release_never_evicts_its_own_class_or_a_smaller_one() {
    // An eviction that took any cached page would trade one two-page page for
    // another, or push out the base pages that a region claims first.
    // A full budget of eight base pages: four base pages and two two-page
    // pages. The last two-page page released finds no room.
    let mut pool = PagePool::new(base_page(), 8 * base_page());
    let pages = claim_all(&mut pool, &[1, 1, 1, 1, 2, 2, 2]);
    give_all(&mut pool, pages);
    assert_eq!(
        pool.cached_bytes(),
        8 * base_page(),
        "a two-page release changed how much a full cache holds",
    );
    let before = pool.counters().recycles();
    let held = claim_all(&mut pool, &[1, 1, 1, 1, 2, 2]);
    assert_eq!(
        pool.counters().recycles() - before,
        held.len() as u64,
        "a page the full cache held before the release left it",
    );
}
