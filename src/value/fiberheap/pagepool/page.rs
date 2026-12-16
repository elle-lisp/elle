// audited: 2026-12-16
//! A self-aligned region page and the backing gauges for region page pools.
//!
//! docs/impl/region/model.md
//! docs/impl/region/pagecache.md

#[cfg(target_os = "linux")]
use super::slab::Slot;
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

/// Map `len` anonymous bytes without counting them in the backing gauges yet.
pub(super) fn map_anonymous(len: usize) -> io::Result<*mut u8> {
    let ptr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            len,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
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
    #[cfg(target_os = "linux")]
    Slab(Slot),
}

/// An exclusive self-aligned range within a mapping.
pub(crate) struct MmapPage {
    ptr: *mut u8,
    len: usize,
    backing: Backing,
}

impl MmapPage {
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
            map_anonymous(len)?
        } else {
            let alloc = len * 2;
            let raw = map_anonymous(alloc)?;
            let trim = Trim::new(raw as usize, alloc, len);
            unsafe {
                unmap(raw as usize, trim.prefix);
                unmap(trim.base + len, trim.suffix);
            }
            trim.base as *mut u8
        };
        record_mapping(len);
        Ok(Self {
            ptr,
            len,
            backing: Backing::Anonymous,
        })
    }

    #[cfg(target_os = "linux")]
    pub(super) fn from_slot(ptr: *mut u8, len: usize, slot: Slot) -> Self {
        debug_assert_eq!(ptr as usize % len, 0);
        Self {
            ptr,
            len,
            backing: Backing::Slab(slot),
        }
    }

    #[cfg(all(test, target_os = "linux"))]
    pub(super) fn backing_base(&self) -> usize {
        match &self.backing {
            Backing::Slab(slot) => slot.raw_base(),
            Backing::Anonymous | Backing::File => self.ptr as usize,
        }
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
        MmapPage {
            ptr,
            len,
            backing: Backing::File,
        }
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
    fn drop(&mut self) {
        #[cfg(target_os = "linux")]
        if let Backing::Slab(slot) = &self.backing {
            slot.release(self.ptr, self.len);
            return;
        }
        unsafe { release_mapping(self.ptr as usize, self.len) };
    }
}

/// Bytes every region page pool maps right now, including unused slab slots.
/// Guarded pages (`--trace=guardfree`) stay mapped and counted on purpose.
///
/// Process-wide by design. `arena/page-claims` reads one heap's claims, so it
/// cannot see a heap another thread owns — and a worker thread's heap is
/// exactly the memory a program that spawns workers has to get back
/// (docs/threads.md). This is the
/// gauge that says whether it did.
pub fn mapped_bytes() -> u64 {
    MAPPED_BYTES.load(Ordering::Relaxed)
}

/// Backing mappings held by all region page pools, independent of OS VMA counts.
pub fn mapping_count() -> u64 {
    MAPPING_COUNT.load(Ordering::Relaxed)
}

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

// SAFETY: Each MmapPage owns its range exclusively. Slab slots share only the
// synchronized free-slot index, and a live slot prevents its slab from unmapping.
unsafe impl Send for MmapPage {}
