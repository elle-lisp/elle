// audited: 2026-12-20
//! A self-aligned region page, and the process-wide gauges of region pages and their mappings.
//!
//! docs/impl/region/model.md
//! docs/impl/region/pagecache.md

use super::{base_page, PageDirty};
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};

/// The cut that turns an over-allocated mapping into a self-aligned page: the
/// aligned base to keep, and the two runs to give back.
pub(super) struct Trim {
    /// Base of the `len`-byte, `len`-aligned page to keep.
    pub(super) base: usize,
    /// Bytes below `base`, unmapped.
    pub(super) prefix: usize,
    /// Bytes above the page, unmapped.
    pub(super) suffix: usize,
}

impl Trim {
    /// The first `len`-aligned `len`-byte window inside `alloc` bytes at `raw`.
    ///
    /// All three pieces are whole OS pages: `len` is a power-of-two multiple of
    /// [`base_page()`], and `mmap` answers with an OS-page-aligned address.
    /// `munmap` refuses any other address.
    pub(super) fn new(raw: usize, alloc: usize, len: usize) -> Self {
        debug_assert!(len.is_power_of_two() && alloc >= 2 * len);
        let base = (raw + len - 1) & !(len - 1);
        let prefix = base - raw;
        Trim {
            base,
            prefix,
            suffix: alloc - prefix - len,
        }
    }
}

/// Give `len` bytes at `addr` back to the OS, and check the kernel took them.
///
/// # Safety
/// `addr` must name a mapping this process owns, of at least `len` bytes.
unsafe fn unmap(addr: usize, len: usize) {
    if len == 0 {
        return;
    }
    let rc = libc::munmap(addr as *mut libc::c_void, len);
    assert_eq!(
        rc,
        0,
        "munmap({addr:#x}, {len}) failed: {}",
        std::io::Error::last_os_error(),
    );
}

/// Map `len` anonymous bytes, with `flags` beside the private anonymous ones,
/// without counting them in the mapping gauges yet.
pub(super) fn map_anonymous(len: usize, flags: libc::c_int) -> io::Result<*mut u8> {
    let ptr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            len,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | flags,
            -1,
            0,
        )
    };
    if ptr == libc::MAP_FAILED {
        Err(io::Error::last_os_error())
    } else {
        Ok(ptr.cast())
    }
}

enum Backing {
    Anonymous,
    /// A private image mapping. The page pool never caches it.
    File,
    /// A page of a chunk, which a discard returns to the chunk free lists.
    #[cfg(target_os = "linux")]
    Chunk,
}

/// An exclusive self-aligned range within a mapping.
pub(crate) struct MmapPage {
    ptr: *mut u8,
    len: usize,
    backing: Backing,
}

impl MmapPage {
    /// The page of `len` bytes at `ptr`, counted in `backed_bytes` until its
    /// drop. Every page is built here.
    fn backed(ptr: *mut u8, len: usize, backing: Backing) -> Self {
        BACKED_BYTES.fetch_add(len as u64, Ordering::Relaxed);
        MmapPage { ptr, len, backing }
    }

    /// Allocate `len` bytes of zero-initialized, self-aligned memory.
    ///
    /// Self-aligned means the returned address is a multiple of `len`.
    /// This is required by `region_of_page_ptr`, which masks a pointer
    /// with `!(len - 1)` to find the page base.
    ///
    /// For a base page, `mmap` already answers with a page-aligned address.
    /// For larger pages we over-allocate 2× and trim (munmap prefix/suffix) to
    /// get a `len`-aligned sub-range.
    pub(super) fn new(len: usize) -> io::Result<Self> {
        debug_assert!(len >= base_page() && len.is_power_of_two());
        let ptr = if len == base_page() {
            map_anonymous(len, 0)?
        } else {
            let alloc = len * 2;
            let raw = map_anonymous(alloc, 0)?;
            let trim = Trim::new(raw as usize, alloc, len);
            unsafe {
                unmap(raw as usize, trim.prefix);
                unmap(trim.base + len, trim.suffix);
            }
            trim.base as *mut u8
        };
        record_mapping(len);
        Ok(Self::backed(ptr, len, Backing::Anonymous))
    }

    /// Wrap a self-aligned page a chunk supplied.
    #[cfg(target_os = "linux")]
    pub(super) fn from_chunk(ptr: *mut u8, len: usize) -> Self {
        debug_assert_eq!(ptr as usize % len, 0);
        Self::backed(ptr, len, Backing::Chunk)
    }

    pub(super) fn is_file_backed(&self) -> bool {
        matches!(self.backing, Backing::File)
    }

    /// Wrap an already-established fixed mapping (a hydrated image page).
    ///
    /// # Safety
    /// `ptr` must be the base of a live `len`-byte private mapping, `len`-aligned
    /// (the masked-header walk requires self-alignment), owned by no other
    /// `MmapPage` — this takes over its `munmap`.
    pub(crate) unsafe fn from_fixed_mapping(ptr: *mut u8, len: usize) -> Self {
        debug_assert!(len >= base_page() && len.is_power_of_two());
        debug_assert_eq!(
            ptr as usize & (len - 1),
            0,
            "hydrated page not self-aligned"
        );
        record_mapping(len);
        Self::backed(ptr, len, Backing::File)
    }

    #[inline]
    pub fn as_mut_ptr(&mut self) -> *mut u8 {
        self.ptr
    }

    #[inline]
    pub fn as_ptr(&self) -> *const u8 {
        self.ptr
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Diagnostic (`--trace=scrub`): zero the spans `dirty` names, so a read
    /// through a pointer that outlived this page's region finds an all-zero
    /// slot and detonates at `arena::deref` instead of returning the dead
    /// region's bytes (docs/impl/region/model.md). Returns
    /// the bytes written.
    pub(super) fn reset(&mut self, dirty: &PageDirty) -> usize {
        let mut written = 0;
        for span in dirty.spans(self.len) {
            let Some(count) = span.end.checked_sub(span.start) else {
                continue;
            };
            unsafe { std::ptr::write_bytes(self.ptr.add(span.start), 0, count) };
            written += count;
        }
        written
    }

    /// Diagnostic (`--trace=guardfree`): make the page inaccessible and leak
    /// the mapping so the address is never reused. A use-after-free then
    /// faults (SIGSEGV) at the exact dereference instead of silently reading
    /// a recycled slot — pinpointing the *use* site to pair with the
    /// free-log's *free* site. Run under gdb to read the backtrace.
    pub(super) fn guard_and_leak(self) {
        unsafe {
            libc::mprotect(self.ptr as *mut libc::c_void, self.len, libc::PROT_NONE);
        }
        std::mem::forget(self); // keep the mapping reserved + inaccessible
    }
}

impl Drop for MmapPage {
    /// Discard the page: a chunk page returns to its free list, and any other
    /// page is unmapped.
    fn drop(&mut self) {
        BACKED_BYTES.fetch_sub(self.len as u64, Ordering::Relaxed);
        match self.backing {
            #[cfg(target_os = "linux")]
            Backing::Chunk => unsafe { super::chunk::discard(self.ptr, self.len) },
            Backing::Anonymous | Backing::File => unsafe {
                release_mapping(self.ptr as usize, self.len)
            },
        }
    }
}

/// The bytes of every region page no pool has discarded, process-wide.
/// `arena/page-claims` reads one heap's claims, so it cannot see a heap another
/// thread owns, and a worker thread's heap is the memory a program that spawns
/// workers has to get back (docs/threads.md). Guarded pages stay counted.
pub fn backed_bytes() -> u64 {
    BACKED_BYTES.load(Ordering::Relaxed)
}

/// The bytes of every mapping the region page pools made: chunks, pages with
/// a mapping of their own, and image pages. A chunk is never unmapped, so its
/// bytes stay counted. Guarded pages stay counted.
pub fn mapped_bytes() -> u64 {
    MAPPED_BYTES.load(Ordering::Relaxed)
}

/// The mappings [`mapped_bytes`] counts, a chunk as one. This is not the
/// kernel's count of virtual memory areas.
pub fn mapping_count() -> u64 {
    MAPPING_COUNT.load(Ordering::Relaxed)
}

static BACKED_BYTES: AtomicU64 = AtomicU64::new(0);
static MAPPED_BYTES: AtomicU64 = AtomicU64::new(0);
static MAPPING_COUNT: AtomicU64 = AtomicU64::new(0);

pub(super) fn record_mapping(len: usize) {
    MAPPED_BYTES.fetch_add(len as u64, Ordering::Relaxed);
    MAPPING_COUNT.fetch_add(1, Ordering::Relaxed);
}

/// # Safety
/// `addr` and `len` must describe a complete mapping counted by `record_mapping`.
pub(super) unsafe fn release_mapping(addr: usize, len: usize) {
    unmap(addr, len);
    MAPPED_BYTES.fetch_sub(len as u64, Ordering::Relaxed);
    MAPPING_COUNT.fetch_sub(1, Ordering::Relaxed);
}

// SAFETY: Each MmapPage owns its range exclusively. A chunk page holds no link
// to the pool that claimed it, and its discard takes the chunk lock.
unsafe impl Send for MmapPage {}
