// audited: 2026-12-20
//! Linux chunks: process-wide mappings that supply region pages, never unmapped, with a free list per size class.
//!
//! docs/impl/region/pagecache.md

use super::page::{map_anonymous, record_mapping, MmapPage};
use super::{size_class, NUM_CLASSES};
use std::io;
use std::sync::{Mutex, PoisonError};

/// The bytes of one chunk.
const CHUNK: usize = 64 << 20;

/// The largest page a chunk supplies. A larger page has a mapping of its own.
pub(super) const MAX_PAGE: usize = CHUNK / 16;

/// Every chunk the process has mapped. Each step below leaves the state whole,
/// so a lock a panic poisoned still guards a usable state.
struct Chunks {
    /// Discarded pages by size class, each ready for a claim.
    free: [Vec<usize>; NUM_CLASSES],
    /// The first unused byte of the newest chunk.
    next: usize,
    /// The end of the newest chunk; 0 before the first.
    end: usize,
}

static CHUNKS: Mutex<Chunks> = Mutex::new(Chunks {
    free: [const { Vec::new() }; NUM_CLASSES],
    next: 0,
    end: 0,
});

fn chunks() -> std::sync::MutexGuard<'static, Chunks> {
    CHUNKS.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Chunks {
    /// The next `len`-aligned `len` bytes of the newest chunk, after a new
    /// chunk when the newest has no room. The unused tail of a full chunk, and
    /// the bytes an alignment skips, stay unused: they cost address space and
    /// no memory.
    fn carve(&mut self, len: usize) -> io::Result<usize> {
        let mut start = self.next.next_multiple_of(len);
        if self.end == 0 || start + len > self.end {
            let base = map_anonymous(CHUNK, libc::MAP_NORESERVE)? as usize;
            record_mapping(CHUNK);
            self.end = base + CHUNK;
            start = base.next_multiple_of(len);
        }
        self.next = start + len;
        Ok(start)
    }
}

/// A `len`-byte self-aligned page from a chunk: a discarded page of its class
/// if one waits, otherwise a fresh range. `len` is a size class no larger than
/// [`MAX_PAGE`].
pub(super) fn claim(len: usize) -> io::Result<MmapPage> {
    debug_assert!(len <= MAX_PAGE && len.is_power_of_two());
    let mut chunks = chunks();
    let addr = match chunks.free[size_class(len)].pop() {
        Some(addr) => addr,
        None => chunks.carve(len)?,
    };
    Ok(MmapPage::from_chunk(addr as *mut u8, len))
}

/// Give the frames of a chunk page back to the OS, and put the page on its
/// class's free list. The address stays mapped.
///
/// # Safety
/// `ptr` must be a `len`-byte page [`claim`] answered, which nothing reads or
/// writes again.
pub(super) unsafe fn discard(ptr: *mut u8, len: usize) {
    // The page is on no list until the push, so no claim sees it before then.
    if libc::madvise(ptr.cast(), len, libc::MADV_DONTNEED) != 0 {
        // The kernel refuses to discard locked pages.
        ptr.write_bytes(0, len);
    }
    chunks().free[size_class(len)].push(ptr as usize);
}
