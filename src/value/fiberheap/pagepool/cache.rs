// audited: 2026-12-07
//! The page pool's free lists and the budget they share: which released pages it keeps, and which it unmaps.
//!
//! docs/impl/region/pagecache.md

use super::{base_page, class_size_of, MmapPage, NUM_CLASSES};

/// The fewest claims in one decay interval.
const INTERVAL: u64 = 1024;

/// The claims an interval lasts for each base page the budget holds.
const CLAIMS_PER_PAGE: u64 = 8;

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
    /// The budget now, from `floor` to `ceiling`.
    max: usize,
    floor: usize,
    ceiling: usize,
    /// The bytes refused at a release while a larger class held a page, less
    /// the bytes of the pages evicted since.
    debt: usize,
    /// The pages each class is owed: refused for lack of room, and not yet
    /// mapped fresh again.
    owed: [usize; NUM_CLASSES],
    /// Claims since the current interval began.
    since: u64,
    /// Whether a release found no room during the current interval.
    refused: bool,
}

impl PageCache {
    /// An empty cache whose budget starts at the floor of `budget` and grows
    /// to its ceiling.
    pub fn new(budget: std::ops::RangeInclusive<usize>) -> Self {
        let (floor, ceiling) = budget.into_inner();
        debug_assert!(
            floor <= ceiling,
            "a page budget's ceiling is below its floor"
        );
        PageCache {
            lists: std::array::from_fn(|_| List::default()),
            bytes: 0,
            max: floor,
            floor,
            ceiling,
            debt: 0,
            owed: [0; NUM_CLASSES],
            since: 0,
            refused: false,
        }
    }

    /// The bytes the cached pages hold together.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// The budget now.
    #[cfg(test)]
    pub fn budget(&self) -> usize {
        self.max
    }

    /// The claims the current interval lasts.
    pub fn interval(&self) -> u64 {
        INTERVAL.max(CLAIMS_PER_PAGE * (self.max / base_page()) as u64)
    }

    /// Count a claim of `class`, and answer a cached page of it if the cache
    /// holds one. The claim that ends an interval first unmaps what decayed. A
    /// claim the cache cannot serve pays a page the class is owed.
    pub fn claim(&mut self, class: usize) -> Option<MmapPage> {
        self.since += 1;
        if self.since >= self.interval() {
            self.since = 0;
            self.end_interval();
        }
        let page = self.take(class);
        if page.is_none() {
            self.grow(class);
        }
        page
    }

    /// Decay after a refusal, or above the floor, and lower the budget by what
    /// decayed, never below the floor.
    fn end_interval(&mut self) {
        let decay = std::mem::take(&mut self.refused) || self.max > self.floor;
        let mut stale = 0;
        for list in &mut self.lists {
            stale += list.end_interval(decay);
        }
        self.bytes -= stale;
        self.max = self.max.saturating_sub(stale).max(self.floor);
    }

    /// Grow the budget by one page of `class`, up to the ceiling, if the class
    /// is owed a page.
    fn grow(&mut self, class: usize) {
        let Some(owed) = self.owed.get_mut(class).filter(|n| **n > 0) else {
            return;
        };
        *owed -= 1;
        self.max = (self.max + class_size_of(base_page(), class)).min(self.ceiling);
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
                if (self.owed[class] + 1) * len <= self.ceiling {
                    self.owed[class] += 1;
                }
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
