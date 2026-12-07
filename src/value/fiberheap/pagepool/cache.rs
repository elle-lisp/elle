// audited: 2026-12-07
//! The page pool's free lists and the budget they share: which released pages it keeps, and which it unmaps.
//!
//! docs/impl/region/pagecache.md

use super::{MmapPage, NUM_CLASSES};

/// The share cap: a page over `max / SHARE` bytes is never cached.
const SHARE: usize = 4;

/// Cached pages by size class. `bytes` is the sum of their lengths, and never
/// exceeds `max`.
pub(super) struct PageCache {
    lists: [Vec<MmapPage>; NUM_CLASSES],
    bytes: usize,
    max: usize,
}

impl PageCache {
    /// An empty cache whose pages may hold `max` bytes together.
    pub fn new(max: usize) -> Self {
        PageCache {
            lists: std::array::from_fn(|_| Vec::new()),
            bytes: 0,
            max,
        }
    }

    /// The bytes the cached pages hold together.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Take a cached page of `class` out of the cache, if it holds one.
    pub fn pop(&mut self, class: usize) -> Option<MmapPage> {
        let page = self.lists.get_mut(class)?.pop()?;
        self.bytes -= page.len();
        Some(page)
    }

    /// Keep `page`, a page of `class`, and answer it in its place in the
    /// cache. A page the cache refuses drops here, which unmaps it, and so
    /// does a page it evicts to make room.
    pub fn admit(&mut self, class: usize, page: MmapPage) -> Option<&mut MmapPage> {
        let len = page.len();
        if class >= NUM_CLASSES || len > self.max / SHARE {
            return None;
        }
        if self.bytes + len > self.max {
            // A page of a larger class is at least twice `len`, and `bytes` is
            // at most `max`, so one eviction always makes room.
            let larger = (class + 1..NUM_CLASSES)
                .rev()
                .find(|&c| !self.lists[c].is_empty())?;
            drop(self.pop(larger));
        }
        debug_assert!(self.bytes + len <= self.max);
        self.bytes += len;
        let list = &mut self.lists[class];
        list.push(page);
        list.last_mut()
    }

    /// The page a claim of `class` would take next, left in the cache.
    #[cfg(test)]
    pub fn peek(&mut self, class: usize) -> Option<&mut MmapPage> {
        self.lists.get_mut(class)?.last_mut()
    }
}
