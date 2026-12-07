// audited: 2026-12-07
//! The page pool's free lists and the budget they share: which released pages it keeps, and which it unmaps.
//!
//! docs/impl/region/pagecache.md

use super::{MmapPage, NUM_CLASSES};

/// The claims in one decay interval.
pub(super) const INTERVAL: u64 = 1024;

/// One size class's cached pages, oldest first, and the fewest the list has
/// held since the current interval began: the pages no claim reached.
#[derive(Default)]
struct List {
    pages: Vec<MmapPage>,
    low: usize,
}

impl List {
    /// Take the newest page. An eviction takes it this way too, so `low`
    /// never counts more pages than the list holds.
    fn pop(&mut self) -> Option<MmapPage> {
        let page = self.pages.pop()?;
        self.low = self.low.min(self.pages.len());
        Some(page)
    }

    /// The length of this class's pages, if the list holds one.
    fn page_len(&self) -> Option<usize> {
        self.pages.last().map(MmapPage::len)
    }

    /// End the interval, and answer the bytes of the pages it unmapped: under
    /// `decay`, the pages no claim reached; otherwise none.
    fn end_interval(&mut self, decay: bool) -> usize {
        let stale = if decay {
            self.pages.drain(..self.low).map(|page| page.len()).sum()
        } else {
            0
        };
        self.low = self.pages.len();
        stale
    }
}

/// Cached pages by size class. `bytes` is the sum of their lengths, and never
/// exceeds `max`.
pub(super) struct PageCache {
    lists: [List; NUM_CLASSES],
    bytes: usize,
    max: usize,
    /// The bytes refused at a release while a larger class held a page, less
    /// the bytes of the pages evicted since.
    debt: usize,
    /// Claims since the cache was made, which mark the decay intervals.
    claims: u64,
    /// Whether a release found no room during the current interval, which
    /// decides whether the interval ends in decay.
    refused: bool,
}

impl PageCache {
    /// An empty cache whose pages may hold `max` bytes together.
    pub fn new(max: usize) -> Self {
        PageCache {
            lists: std::array::from_fn(|_| List::default()),
            bytes: 0,
            max,
            debt: 0,
            claims: 0,
            refused: false,
        }
    }

    /// The bytes the cached pages hold together.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Count a claim of `class`, and answer a cached page of it if the cache
    /// holds one. The claim that ends an interval in which a release found no
    /// room first unmaps what decayed.
    pub fn claim(&mut self, class: usize) -> Option<MmapPage> {
        self.claims += 1;
        if self.claims.is_multiple_of(INTERVAL) {
            let decay = std::mem::take(&mut self.refused);
            for list in &mut self.lists {
                self.bytes -= list.end_interval(decay);
            }
        }
        self.take(class)
    }

    /// Take the newest page of `class` out of the cache.
    fn take(&mut self, class: usize) -> Option<MmapPage> {
        let page = self.lists.get_mut(class)?.pop()?;
        self.bytes -= page.len();
        Some(page)
    }

    /// Keep `page`, a page of `class`, and answer it in its place in the
    /// cache. A page the cache refuses drops here, which unmaps it, and so
    /// does a page it evicts to make room.
    pub fn admit(&mut self, class: usize, page: MmapPage) -> Option<&mut MmapPage> {
        let len = page.len();
        if class >= NUM_CLASSES || len > self.max {
            return None;
        }
        if self.bytes + len > self.max {
            let larger = class + 1..NUM_CLASSES;
            let covered = larger
                .clone()
                .rev()
                .find(|&c| self.lists[c].page_len().is_some_and(|l| l <= self.debt));
            let Some(victim) = covered else {
                self.refused = true;
                if larger
                    .into_iter()
                    .any(|c| self.lists[c].page_len().is_some())
                {
                    self.debt += len;
                }
                return None;
            };
            // A page of a larger class is at least twice `len`, and `bytes` is
            // at most `max`, so one eviction always makes room.
            let evicted = self.take(victim).map_or(0, |page| page.len());
            self.debt -= evicted;
        }
        debug_assert!(self.bytes + len <= self.max);
        self.bytes += len;
        let list = &mut self.lists[class].pages;
        list.push(page);
        list.last_mut()
    }

    /// The page a claim of `class` would take next, left in the cache.
    #[cfg(test)]
    pub fn peek(&mut self, class: usize) -> Option<&mut MmapPage> {
        self.lists.get_mut(class)?.pages.last_mut()
    }
}
