// audited: 2026-12-07
//! Per-thread page cache for region allocation.
//!
//! docs/impl/region/model.md
//! docs/impl/region/pagecache.md
//!
//! `PagePool` caches mmap'd pages organized by size class. When a region
//! needs a new page, it claims one from the pool (or mmaps fresh). When a
//! region is freed, its pages return to the pool, and `PageCache` decides
//! which of them the pool keeps.
//!
//! A page moves between a region and the cache untouched, in both directions:
//! no system call, no byte read or written, because the claimant stamps the
//! header and writes every slot it hands out. Under `--trace=scrub` a release
//! additionally blanks the spans the dying region wrote (`PageDirty`), so a
//! read through a pointer that outlived its region detonates instead of
//! returning plausible bytes. See docs/impl/region/model.md.

mod cache;
mod hist;
mod page;

use cache::PageCache;
pub(crate) use hist::dump_page_hist;
use hist::record_claim;
#[cfg(test)]
use page::Trim;
pub(crate) use page::{mapped_bytes, MmapPage};

/// The smallest base page this runtime uses, and the floor
/// `--region-page-size` applies. No supported host reports an OS page below
/// this.
const MIN_BASE_PAGE: usize = 4096;

/// The OS base page size — the smallest region page and the unit that `mmap`,
/// `munmap`, `mprotect`, and RSS accounting all work in. Region pages never go
/// below this: a sub-page "page" would still cost a full OS page (no RSS win),
/// and would break per-region `munmap` and the guardfree `mprotect` (both
/// OS-page-granular). Size classes are powers-of-two multiples of it.
///
/// Asked of the OS once and cached. Both accounting gauges the pool keeps
/// (`cached_bytes` and [`mapped_bytes`]) count the length a page records, so
/// that length has to be the length the kernel charges — see
/// docs/impl/region/model.md.
pub(crate) fn base_page() -> usize {
    static BASE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *BASE.get_or_init(|| derive_base_page(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }))
}

/// The base page for an OS-reported page size. An answer the size-class
/// arithmetic cannot use — a `sysconf` failure (`-1`), a page below
/// [`MIN_BASE_PAGE`], or a non-power-of-two — takes the floor instead.
fn derive_base_page(os_page: libc::c_long) -> usize {
    match usize::try_from(os_page) {
        Ok(n) if n >= MIN_BASE_PAGE && n.is_power_of_two() => n,
        _ => MIN_BASE_PAGE,
    }
}

/// What a dying region wrote into one of its pages: the object slots it filled,
/// bumping up, and the inline-data suffix it filled, bumping down. The gap
/// between them it never touched. This is what `--trace=scrub` zeroes, and
/// bounding the scrub to these spans is what makes it cost the region's own
/// footprint rather than a page (docs/impl/region/model.md).
///
/// **The page header is not one of the spans.** A cached page keeps the
/// `(region, generation, store)` stamp of the region that died on it, so a
/// pointer that outlived that region resolves to a page whose generation no
/// longer matches — the debug-build panic at the exact deref site
/// (docs/impl/region/generations.md). Zeroing offset 0 would leave that
/// pointer with no header to find. The object span therefore starts after the
/// header, and only `RegionPage` in [`super::regionpool`] — the one type that
/// knows where the header ends and where each cursor stopped — builds one.
#[derive(Clone, Debug)]
pub(crate) struct PageDirty {
    /// Written object slots, from the first byte after the page header up to
    /// the object cursor.
    objects: std::ops::Range<usize>,
    /// Written inline data, from the data cursor to the end of the page.
    data: std::ops::Range<usize>,
}

impl PageDirty {
    /// The spans of a page whose object slots filled `objects` and whose inline
    /// data filled `data`. The two cursors grow toward each other, so the object
    /// span ends at or before the data span begins — the assertion that catches
    /// the two handed over the wrong way round.
    pub fn new(objects: std::ops::Range<usize>, data: std::ops::Range<usize>) -> Self {
        debug_assert!(
            objects.end <= data.start,
            "page spans crossed: objects {objects:?} overlap data {data:?} — \
             the two arguments are swapped",
        );
        PageDirty { objects, data }
    }

    /// Every byte of a `len`-byte page, header included — the spans for a page
    /// that never carried a region layout, so there is no stamp to preserve.
    #[cfg(test)]
    pub fn whole(len: usize) -> Self {
        PageDirty::new(0..len, len..len)
    }

    /// The two spans clamped to a `len`-byte page.
    fn spans(&self, len: usize) -> [std::ops::Range<usize>; 2] {
        let clamp = |r: &std::ops::Range<usize>| r.start.min(len)..r.end.min(len);
        [clamp(&self.objects), clamp(&self.data)]
    }
}

/// Size class index for a given page size. Class 0 is [`base_page()`]; each
/// class above it doubles.
fn size_class(size: usize) -> usize {
    size_class_of(base_page(), size)
}

/// [`size_class`] against an explicit base — the ladder as a pure function, so
/// its arithmetic is checkable for a page size this host does not have.
pub(crate) fn size_class_of(base: usize, size: usize) -> usize {
    debug_assert!(size >= base && size.is_power_of_two());
    (size.trailing_zeros() - base.trailing_zeros()) as usize
}

/// The page size of class `class` on a ladder rooted at `base`.
pub(crate) fn class_size_of(base: usize, class: usize) -> usize {
    base << class
}

/// Number of size classes to track: the base page through `base << 10`.
const NUM_CLASSES: usize = 11;

/// Live counters for one `PagePool` — the measurement surface behind the
/// `arena/page-claims` and `arena/page-bytes` gauges (docs/impl/region/diagnostics.md)
/// and behind the contract tests for the claim path (docs/impl/region/model.md). All
/// are monotonic and always on: a counter a release binary does not keep is a counter
/// a test cannot read.
#[derive(Default)]
pub(crate) struct PoolCounters {
    /// Pages handed out by `claim`, fresh mappings and recycled pages alike.
    claims: u64,
    /// Claims served from a free list instead of a fresh `mmap`.
    recycles: u64,
    /// The bytes of the pages `claim` handed out.
    bytes: u64,
}

impl PoolCounters {
    /// Pages handed out, fresh and recycled alike.
    pub fn claims(&self) -> u64 {
        self.claims
    }

    /// Claims served from a free list.
    #[cfg(test)]
    pub fn recycles(&self) -> u64 {
        self.recycles
    }

    /// The bytes of the pages handed out, fresh and recycled alike.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }
}

/// Per-thread page cache.
///
/// Caches pages by size class for reuse across region lifetimes.
pub(crate) struct PagePool {
    /// The released pages kept for reuse, within a budget that grows from
    /// `--page-pool-max` to `--page-pool-ceiling`.
    cache: PageCache,
    /// Initial page size for new regions (CLI: --region-page-size).
    initial_page_size: usize,
    /// Live traffic counters. See [`PoolCounters`].
    counters: PoolCounters,
}

impl PagePool {
    /// A pool whose budget is fixed at `max_cached` bytes.
    pub fn new(initial_page_size: usize, max_cached: usize) -> Self {
        Self::growing(initial_page_size, max_cached..=max_cached)
    }

    /// A pool whose budget starts at the floor of `budget` and grows with
    /// demand to its ceiling.
    pub fn growing(initial_page_size: usize, budget: std::ops::RangeInclusive<usize>) -> Self {
        PagePool {
            cache: PageCache::new(budget),
            initial_page_size,
            counters: PoolCounters::default(),
        }
    }

    /// The cache's budget now.
    #[cfg(test)]
    pub fn budget(&self) -> usize {
        self.cache.budget()
    }

    /// The claims the cache's current decay interval lasts.
    #[cfg(test)]
    pub fn decay_interval(&self) -> u64 {
        self.cache.interval()
    }

    /// This pool's live traffic counters.
    pub fn counters(&self) -> &PoolCounters {
        &self.counters
    }

    /// Initial page size for new regions.
    #[inline]
    pub fn initial_page_size(&self) -> usize {
        self.initial_page_size
    }

    /// Claim a page of exactly `size` bytes.
    ///
    /// Pops from the free list if available (O(1)), otherwise mmaps fresh. A
    /// fresh mapping is zero; a recycled page holds whatever its last region
    /// wrote, because the claimant writes every slot before anything reads it
    /// (docs/impl/region/model.md). So a recycled page costs a free-list pop:
    /// no system call for it, no page byte touched, and no fault on memory
    /// that is already resident. The claim that ends a decay interval also
    /// unmaps the stale pages of every class. The caller stamps the header,
    /// which until then still carries the dead region's stamp.
    pub fn claim(&mut self, size: usize) -> MmapPage {
        let size = size.next_power_of_two().max(base_page());
        record_claim(size);
        self.counters.claims += 1;
        self.counters.bytes += size as u64;
        if let Some(page) = self.cache.claim(size_class(size)) {
            self.counters.recycles += 1;
            // Nothing to do to the page: the caller stamps the header and
            // writes every slot it hands out.
            return page;
        }
        MmapPage::new(size).expect("pagepool: mmap failed")
    }

    /// Return a single page to the cache, `dirty` naming the spans its region
    /// wrote.
    ///
    /// The page keeps its contents: the next claimant stamps the header and
    /// writes every slot it hands out, so blanking the body would be work with
    /// no reader (docs/impl/region/model.md). Under
    /// `--trace=scrub` the body is blanked anyway, over `dirty` only, so that a
    /// read through a pointer that outlived its region finds zeros and detonates
    /// at the deref instead of returning the dead region's bytes.
    ///
    /// A page the cache refuses is munmapped, and is never scrubbed: `munmap`
    /// erases the work, and an unmapped address faults on its own.
    pub fn release(&mut self, page: MmapPage, dirty: PageDirty) {
        if crate::value::fiberheap::freelog::guard_armed() {
            page.guard_and_leak();
            return;
        }
        if page.file_backed {
            // A hydrated image page: never cached, never recycled — drop
            // unmaps it (see `MmapPage::file_backed`).
            return;
        }
        let class = size_class(page.len().next_power_of_two().max(base_page()));
        if let Some(kept) = self.cache.admit(class, page) {
            if crate::value::fiberheap::freelog::scrub_armed() {
                kept.reset(&dirty);
            }
        }
    }

    /// Total cached bytes.
    pub fn cached_bytes(&self) -> usize {
        self.cache.bytes()
    }

    /// The page a `size`-class claim would recycle next, for the tests that
    /// read or mark a cached page's bytes behind the pool's back.
    #[cfg(test)]
    pub fn peek_cached(&mut self, size: usize) -> Option<&mut MmapPage> {
        self.cache
            .peek(size_class(size.next_power_of_two().max(base_page())))
    }
}

impl Default for PagePool {
    fn default() -> Self {
        Self::new(base_page(), 4 * 1024 * 1024)
    }
}

#[cfg(test)]
mod tests;
