// audited: 2026-12-07
//! Unit tests for the page cache's budget: the debt that evicts a larger page, and the decay that unmaps stale ones.
//!
//! docs/impl/region/pagecache.md

use super::*;

/// Claim one page of each length, in base pages.
fn claim_all(pool: &mut PagePool, lengths: &[usize]) -> Vec<MmapPage> {
    lengths.iter().map(|n| pool.claim(n * base_page())).collect()
}

/// Release `page` to `pool` with every byte dirty.
fn give_back(pool: &mut PagePool, page: MmapPage) {
    let dirty = all_of(&page);
    pool.release(page, dirty);
}

/// Release every page, in order.
fn give_all(pool: &mut PagePool, pages: Vec<MmapPage>) {
    for page in pages {
        give_back(pool, page);
    }
}

/// Whether the cache holds a page `n` base pages long.
fn holds(pool: &mut PagePool, n: usize) -> bool {
    pool.peek_cached(n * base_page()).is_some()
}

/// The pages mapped fresh so far.
fn fresh(pool: &PagePool) -> u64 {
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
    assert!(holds(&mut pool, 4), "a page of the whole budget was refused");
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

/// Claim and release a page `n` base pages long until the pool has counted
/// `claims`.
fn churn_until(pool: &mut PagePool, n: usize, claims: u64) {
    while pool.counters().claims() < claims {
        let page = pool.claim(n * base_page());
        give_back(pool, page);
    }
}

#[test]
fn decay_unmaps_the_pages_no_claim_reached_in_an_interval() {
    // Three base pages and a four-page page sit in the cache, and every claim
    // after them takes the newest base page and gives it back. The other two
    // base pages and the four-page page are stale. The first interval holds
    // them all, because they arrived during it.
    let interval = cache::INTERVAL;
    let mut pool = PagePool::default();
    let pages = claim_all(&mut pool, &[1, 1, 1, 4]);
    give_all(&mut pool, pages);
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
fn decay_after_an_eviction_unmaps_only_the_pages_left() {
    // The trap: an eviction takes a page that the interval counted as stale.
    // Decay must then unmap what is left of the class, and must not count the
    // eviction as a claim. A page longer than the budget ticks the claim
    // count and touches no list.
    let interval = cache::INTERVAL;
    let mut pool = PagePool::new(base_page(), 8 * base_page());
    let base = claim_all(&mut pool, &[1; 9]);
    let large = pool.claim(4 * base_page());
    give_back(&mut pool, large);
    let mut base = base.into_iter();
    give_all(&mut pool, base.by_ref().take(4).collect());
    churn_until(&mut pool, 16, interval);
    give_all(&mut pool, base.collect());
    assert!(!holds(&mut pool, 4), "the debt did not evict the four-page page");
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
    let interval = cache::INTERVAL;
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
    let interval = cache::INTERVAL;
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
