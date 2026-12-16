// audited: 2026-12-16
//! Linux regression tests for the mappings behind small region pages.
//!
//! docs/impl/region/pagecache.md

use super::*;
use std::collections::BTreeSet;

#[test]
fn sparse_live_region_pages_share_slab_mappings() {
    const PAGES: usize = 512;
    let len = base_page();
    let mut pool = PagePool::new(len, 0);
    let mut pages: Vec<_> = (0..PAGES).map(|_| pool.claim(len)).collect();
    for (i, page) in pages.iter_mut().enumerate() {
        unsafe { page.as_mut_ptr().cast::<usize>().write(i) };
    }
    let live: Vec<_> = pages
        .into_iter()
        .enumerate()
        .filter(|(i, _)| i % 2 == 0)
        .collect();
    let backings: BTreeSet<_> = live.iter().map(|(_, page)| page.backing_base()).collect();
    // Every slab contains an even number of slots, so each still has live pages.
    assert_eq!(backings.len(), PAGES.div_ceil(slab::slots_per_slab(len)));
    assert_eq!(pool.cached_bytes(), 0);
    for (i, page) in live {
        assert_eq!(unsafe { page.as_ptr().cast::<usize>().read() }, i);
    }
}

#[test]
fn discarded_slot_can_be_reused_and_a_live_slot_can_outlive_the_pool() {
    let len = (2 * base_page()).min(slab::MAX_PAGE);
    let mut pool = PagePool::new(len, 0);
    let mut first = pool.claim(len);
    let mut second = pool.claim(len);
    let address = first.as_ptr() as usize;
    assert_eq!(address % len, 0);
    assert_eq!(second.as_ptr() as usize % len, 0);
    unsafe {
        first.as_mut_ptr().write(42);
        second.as_mut_ptr().write(43);
    }
    pool.release(first, PageDirty::whole(len));
    let reused = pool.claim(len);
    assert_eq!(reused.as_ptr() as usize, address);
    assert_eq!(unsafe { reused.as_ptr().read() }, 0);
    drop(reused);
    drop(pool);
    std::thread::spawn(move || {
        assert_eq!(unsafe { second.as_ptr().read() }, 43);
        drop(second);
    })
    .join()
    .unwrap();
}
