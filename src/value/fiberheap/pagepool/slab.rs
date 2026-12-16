// audited: 2026-12-16
//! Linux mappings that supply small region pages without making a VMA for each live page.
//!
//! docs/impl/region/pagecache.md

use super::page::{map_anonymous, record_mapping, release_mapping, MmapPage};
use super::{base_page, size_class, MIN_BASE_PAGE};
use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex};

pub(super) const MAX_PAGE: usize = 64 * 1024;
const CLASSES: usize = (MAX_PAGE / MIN_BASE_PAGE).ilog2() as usize + 1;

pub(super) fn slots_per_slab(len: usize) -> usize {
    (256 * 1024 / len).clamp(8, u64::BITS as usize)
}

fn free_mask(len: usize) -> u64 {
    u64::MAX >> (u64::BITS as usize - slots_per_slab(len))
}

/// Only partially occupied slabs appear in the maps. The set bits name free
/// slots. Full slabs need no entry, and empty slabs hold no mapping.
#[derive(Default)]
pub(super) struct Slabs(Mutex<[BTreeMap<usize, u64>; CLASSES]>);

/// A slot keeps the slab index alive even if the page moves to a parcel or to
/// another heap. The mapping stays live until the last slot goes away.
pub(super) struct Slot {
    slabs: Arc<Slabs>,
    raw: usize,
}

fn mapping_len(len: usize) -> usize {
    // Keep the alignment padding mapped so mapping a slab does not punch holes.
    slots_per_slab(len) * len + len - base_page()
}

impl Slabs {
    pub(super) fn claim(self: &Arc<Self>, len: usize) -> io::Result<MmapPage> {
        let mut classes = self.0.lock().unwrap();
        let partial = &mut classes[size_class(len)];
        let (raw, index) = if let Some(mut entry) = partial.first_entry() {
            let raw = *entry.key();
            let free = entry.get_mut();
            let index = free.trailing_zeros() as usize;
            *free &= *free - 1;
            if *free == 0 {
                entry.remove();
            }
            (raw, index)
        } else {
            let bytes = mapping_len(len);
            let raw = map_anonymous(bytes)? as usize;
            record_mapping(bytes);
            partial.insert(raw, free_mask(len) & !1);
            (raw, 0)
        };
        let addr = raw.next_multiple_of(len) + index * len;
        Ok(MmapPage::from_slot(
            addr as *mut u8,
            len,
            Slot {
                slabs: Arc::clone(self),
                raw,
            },
        ))
    }
}

impl Slot {
    #[cfg(test)]
    pub(super) fn raw_base(&self) -> usize {
        self.raw
    }

    /// Return the slot without punching a hole in its slab. On Linux,
    /// DONTNEED drops the physical frames and makes the next use zero-filled.
    pub(super) fn release(&self, ptr: *mut u8, len: usize) {
        let mut classes = self.slabs.0.lock().unwrap();
        let partial = &mut classes[size_class(len)];
        let index = (ptr as usize - self.raw.next_multiple_of(len)) / len;
        let free = partial.entry(self.raw).or_default();
        *free |= 1 << index;
        if *free == free_mask(len) {
            partial.remove(&self.raw);
            unsafe { release_mapping(self.raw, mapping_len(len)) };
        } else {
            // The lock prevents reuse until discard or zero-fill returns.
            let rc = unsafe { libc::madvise(ptr.cast(), len, libc::MADV_DONTNEED) };
            if rc != 0 {
                // The kernel can refuse to discard locked pages.
                unsafe { ptr.write_bytes(0, len) };
            }
        }
    }
}
