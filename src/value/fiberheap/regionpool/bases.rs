// audited: 2026-12-03
//! The bases of the pages a region pool claimed or attached: one lookup says whether a found base is the pool's page.
//!
//! docs/impl/region/generations.md

use rustc_hash::FxHashSet;

/// The base address of every page a pool claimed or attached. A hydrated
/// image's pages stay out, because the store's interval table answers for
/// them before any lookup reaches a pool.
#[derive(Default)]
pub(super) struct PageBases(FxHashSet<usize>);

impl PageBases {
    /// Enter the base of a page the pool just took.
    pub(super) fn insert(&mut self, base: usize) {
        let fresh = self.0.insert(base);
        debug_assert!(fresh, "the page at {base:#x} entered its pool twice");
    }

    pub(super) fn contains(&self, base: usize) -> bool {
        self.0.contains(&base)
    }

    /// Forget every page, keeping the room for the region the pool serves next.
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }

    pub(super) fn capacity(&self) -> usize {
        self.0.capacity()
    }
}
