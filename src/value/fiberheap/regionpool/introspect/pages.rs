// audited: 2026-12-03
//! What a region pool can say about itself: its live objects, its pages, and whether it owns a pointer.
//!
//! docs/impl/region/model.md

use super::super::*;

#[cfg(test)]
thread_local! {
    static PAGE_PROBES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Count one page record a resolver compared.
#[cfg(test)]
fn count_probe() {
    PAGE_PROBES.with(|n| n.set(n.get() + 1));
}

impl RegionPool {
    /// The page records this thread's resolvers have compared, so a test can
    /// show that a resolution compared a bounded number.
    #[cfg(test)]
    pub(crate) fn page_probes() -> u64 {
        PAGE_PROBES.with(std::cell::Cell::get)
    }
    #[allow(dead_code)]
    pub fn obj_count(&self) -> usize {
        self.obj_count
    }
    /// The `HeapTag` of every live object in this region, in allocation order.
    /// Drives the `arena/dump` diagnostic. A region's object *kinds* are what
    /// localise a leak (a stray `Fiber` or `Closure` region names the unfreed
    /// value), which the bare counts of `region_info_vec` cannot.
    pub fn debug_tags(&self) -> Vec<crate::value::heap::HeapTag> {
        let mut out = Vec::new();
        for &ptr in self.dtors.iter().chain(self.ref_objs.iter()) {
            if !ptr.is_null() {
                out.push(unsafe { (*ptr).tag() });
            }
        }
        out
    }
    /// Every live object in this region, in allocation order. The free path's
    /// fiber-discharge walk reads this to find parked `Fiber` objects whose
    /// chain state must be released with the region (`teardown_set`).
    pub(crate) fn live_objects(&self) -> impl Iterator<Item = &HeapObject> {
        self.dtors
            .iter()
            .chain(self.ref_objs.iter())
            .filter(|p| !p.is_null())
            .map(|&p| unsafe { &*p })
    }
    /// Total committed bytes across all pages.
    pub fn allocated_bytes(&self) -> usize {
        self.pages.iter().map(|p| p.page.len()).sum()
    }
    /// (base, end) address range of every page this region owns.
    /// Used by the free-log diagnostic to attribute UAF addresses.
    pub fn page_ranges(&self) -> Vec<(usize, usize)> {
        self.pages
            .iter()
            .map(|p| {
                let base = p.page.as_ptr() as usize;
                (base, base + p.page.len())
            })
            .collect()
    }
    /// Whether `base` is the base of a page this pool claimed or attached: the
    /// one lookup behind `RegionStore::owning_region`, whatever the page count.
    pub(crate) fn holds_base(&self, base: usize) -> bool {
        #[cfg(test)]
        count_probe();
        self.bases.contains(base)
    }
    /// Check if a pointer falls within any of this region's pages, by a scan.
    /// A hydrated image's pages answer with one range check. The debug build
    /// checks [`Self::holds_base`] against this.
    #[cfg(any(test, debug_assertions))]
    pub fn owns(&self, ptr: *const ()) -> bool {
        let claimed = self.image.as_ref().map_or(0, |s| s.pages);
        self.image_contains(ptr as usize)
            || self.pages[claimed..].iter().any(|p| {
                let base = p.page.as_ptr() as usize;
                (base..base + p.page.len()).contains(&(ptr as usize))
            })
    }
    /// The number of pages this region owns.
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }
}
