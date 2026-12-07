// audited: 2026-12-07
//! Unit tests for the page cache's budget: the share cap, and a release that evicts larger classes.
//!
//! docs/impl/region/pagecache.md

use super::*;

/// Release `page` to `pool` with every byte dirty.
fn give_back(pool: &mut PagePool, page: MmapPage) {
    let dirty = all_of(&page);
    pool.release(page, dirty);
}

#[test]
fn a_page_over_a_quarter_of_the_budget_is_never_cached() {
    // The counter-factual: an empty cache admits any page that fits, so the
    // default budget takes one 4 MiB page, the last page of a large region,
    // and that page alone fills it.
    let budget = 16 * base_page();
    let mut pool = PagePool::new(base_page(), budget);
    let quarter = pool.claim(budget / 4);
    let half = pool.claim(budget / 2);
    give_back(&mut pool, half);
    assert_eq!(
        pool.cached_bytes(),
        0,
        "a page of half the budget was cached"
    );
    give_back(&mut pool, quarter);
    assert_eq!(
        pool.cached_bytes(),
        budget / 4,
        "a page of exactly a quarter of the budget was not cached",
    );
}

#[test]
fn a_release_evicts_the_largest_class_first() {
    // A full budget of sixteen base pages: two four-page pages and four
    // two-page pages. A base page needs one page of room. Evicting one
    // four-page page leaves thirteen; evicting a two-page page instead would
    // leave fifteen.
    let base = base_page();
    let mut pool = PagePool::new(base, 16 * base);
    let pages: Vec<MmapPage> = [4, 4, 2, 2, 2, 2]
        .iter()
        .map(|n| pool.claim(n * base))
        .collect();
    for page in pages {
        give_back(&mut pool, page);
    }
    assert_eq!(pool.cached_bytes(), 16 * base);
    let small = pool.claim(base);
    give_back(&mut pool, small);
    assert!(
        pool.peek_cached(base).is_some(),
        "a full cache of larger pages refused a base page",
    );
    assert_eq!(
        pool.cached_bytes(),
        13 * base,
        "the release did not evict exactly one page of the largest class",
    );
}

#[test]
fn a_release_never_evicts_its_own_class_or_a_smaller_one() {
    // The trap on the other side: an eviction that took any cached page would
    // trade one two-page page for another, or push out the base pages that
    // carry the traffic, and gain nothing.
    // A full budget of eight base pages: four base pages and two two-page
    // pages. The last two-page page released finds no room.
    let base = base_page();
    let mut pool = PagePool::new(base, 8 * base);
    let pages: Vec<MmapPage> = [1, 1, 1, 1, 2, 2, 2]
        .iter()
        .map(|n| pool.claim(n * base))
        .collect();
    for page in pages {
        give_back(&mut pool, page);
    }
    assert_eq!(
        pool.cached_bytes(),
        8 * base,
        "a two-page release changed how much a full cache holds",
    );
    let before = pool.counters().recycles();
    let held: Vec<MmapPage> = [1, 1, 1, 1, 2, 2]
        .iter()
        .map(|n| pool.claim(n * base))
        .collect();
    assert_eq!(
        pool.counters().recycles() - before,
        held.len() as u64,
        "a page the full cache held before the release left it",
    );
}

#[test]
fn base_pages_recycle_after_the_largest_regions_die() {
    // What a long-running program met: large regions died and left their
    // largest pages in the cache, and every small region after them mapped
    // and unmapped a fresh base page. Release one page of each class, largest
    // first, then run small regions on the default budget.
    let mut pool = PagePool::default();
    let pages: Vec<MmapPage> = (0..NUM_CLASSES)
        .map(|class| pool.claim(class_size_of(base_page(), class)))
        .collect();
    for page in pages.into_iter().rev() {
        give_back(&mut pool, page);
    }
    let before = pool.counters().recycles();
    for _ in 0..3 {
        let page = pool.claim(base_page());
        give_back(&mut pool, page);
    }
    assert_eq!(
        pool.counters().recycles() - before,
        3,
        "a base-page claim mapped fresh after large pages filled the cache",
    );
}
