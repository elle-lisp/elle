// audited: 2026-12-24
//! The grapheme cache in a string's shell: its count, what its reads have cost, and its map's extent.
//!
//! docs/impl/graphemes.md
//!
//! The cache trusts its caller for the text: each method that takes a length
//! or bytes takes those of the string whose shell holds it.

use std::cell::Cell;

use crate::segment::map::GraphemeMap;
use crate::segment::Generation;

/// The shortest text, in bytes, that gets a map.
const MAP_MIN: usize = 64;

/// What earlier reads of one string learned. Every field is zero when nothing
/// is known, so the zeros an image file holds read as an empty cache.
#[repr(C)]
pub struct GraphemeCache {
    /// The graphemes of the text, or 0 when unknown.
    count: Cell<u32>,
    /// The bytes reads have segmented since the text last changed.
    walked: Cell<u32>,
    /// The map's extent, or null. A [`Head`], then the ranks, then the bits.
    extent: Cell<*mut u64>,
}

/// The first word of a map's extent.
#[derive(Clone, Copy)]
#[repr(C)]
struct Head {
    /// The words of the extent, this one included.
    words: u32,
    /// Whether the extent describes the text as it is now.
    live: bool,
}

const _: () = assert!(std::mem::size_of::<Head>() == std::mem::size_of::<u64>());

/// Whether each grapheme of `text` is one byte: ASCII, with no CR before an LF.
fn is_plain(text: &[u8]) -> bool {
    text.is_ascii() && !(text.contains(&b'\r') && text.windows(2).any(|pair| pair == b"\r\n"))
}

impl GraphemeCache {
    /// A cache that holds `count`, when it is known.
    pub fn counted(count: Option<usize>) -> Self {
        GraphemeCache {
            count: Cell::new(count.and_then(|n| u32::try_from(n).ok()).unwrap_or(0)),
            walked: Cell::new(0),
            extent: Cell::new(std::ptr::null_mut()),
        }
    }

    /// The cache of a new string over `text`, which holds the count when the
    /// text is plain.
    pub fn scanned(text: &[u8]) -> Self {
        GraphemeCache::counted(is_plain(text).then_some(text.len()))
    }

    /// The graphemes of a text of `len` bytes, when known.
    pub fn count(&self, len: usize) -> Option<usize> {
        let count = self.count.get() as usize;
        (count > 0 || len == 0).then_some(count)
    }

    /// Whether a text of `len` bytes is known to be plain.
    pub fn is_plain(&self, len: usize) -> bool {
        self.count.get() as usize == len
    }

    /// Record that a read segmented `bytes` of the text from its start.
    pub fn spend(&self, bytes: usize) {
        let spent = u32::try_from(bytes).unwrap_or(u32::MAX);
        self.walked.set(self.walked.get().saturating_add(spent));
    }

    /// Record the count a read of all `len` bytes found.
    pub fn learn(&self, count: usize, len: usize) {
        self.count.set(u32::try_from(count).unwrap_or(0));
        self.spend(len);
    }

    /// The bytes a read of a text of `len` bytes may segment before it must
    /// build the map. A text that gets no map has no limit.
    pub fn allowance(&self, len: usize) -> usize {
        if len < MAP_MIN || u32::try_from(len).is_err() {
            return usize::MAX;
        }
        len.saturating_sub(self.walked.get() as usize)
    }

    fn head(&self) -> Option<Head> {
        let extent = self.extent.get();
        // SAFETY: an extent begins with the head `build` wrote, and lies in the
        // region of the shell this cache is part of.
        (!extent.is_null()).then(|| unsafe { extent.cast::<Head>().read() })
    }

    /// Where the ranks and the bits of a text of `len` bytes lie in `extent`,
    /// and the words the whole extent needs.
    fn layout(extent: *mut u64, len: usize) -> (*mut u32, *mut u64, usize) {
        let (ranks, bits) = GraphemeMap::room(len);
        let bits_at = 1 + ranks.div_ceil(2);
        (
            extent.wrapping_add(1).cast(),
            extent.wrapping_add(bits_at),
            bits_at + bits,
        )
    }

    /// The map of a text of `len` bytes, when one describes it.
    pub fn map(&self, len: usize) -> Option<GraphemeMap<'_>> {
        self.head().filter(|head| head.live)?;
        let (ranks, bits) = GraphemeMap::room(len);
        let (ranks_at, bits_at, _) = Self::layout(self.extent.get(), len);
        // SAFETY: a live extent holds the ranks and the bits `build` wrote for
        // this text, and a write to the text clears `live` first.
        Some(unsafe {
            GraphemeMap::over(
                std::slice::from_raw_parts(ranks_at, ranks),
                std::slice::from_raw_parts(bits_at, bits),
            )
        })
    }

    /// Build the map of `text` under `gen`, in the extent this cache keeps when
    /// the map fits, and otherwise in one that `room` claims, at least twice
    /// the size.
    pub fn build(&self, text: &str, gen: Generation, room: impl FnOnce(usize) -> *mut u64) {
        let (_, _, needed) = Self::layout(self.extent.get(), text.len());
        let held = self.head().map_or(0, |head| head.words as usize);
        let words = if needed <= held {
            held
        } else {
            let words = needed.max(2 * held);
            self.extent.set(room(words));
            words
        };
        let extent = self.extent.get();
        let (ranks, bits) = GraphemeMap::room(text.len());
        let (ranks_at, bits_at, _) = Self::layout(extent, text.len());
        // SAFETY: the extent holds `words >= needed` words, which the head, the
        // ranks and the bits divide without overlap. Every word is written
        // before a slice covers it, and no map is borrowed while one is built.
        let count = unsafe {
            std::ptr::write_bytes(extent, 0, needed);
            GraphemeMap::build(
                text,
                gen,
                std::slice::from_raw_parts_mut(ranks_at, ranks),
                std::slice::from_raw_parts_mut(bits_at, bits),
            )
        };
        self.set_head(Head {
            words: u32::try_from(words).expect("a map is shorter than its text"),
            live: true,
        });
        self.count.set(count as u32);
    }

    fn set_head(&self, head: Head) {
        // SAFETY: the caller has an extent, and its first word is the head.
        unsafe { self.extent.get().cast::<Head>().write(head) };
    }

    /// Forget all but the count, which becomes `count`.
    fn reset(&self, count: Option<usize>) {
        if let Some(head) = self.head() {
            self.set_head(Head {
                live: false,
                ..head
            });
        }
        self.count.set(GraphemeCache::counted(count).count.get());
        self.walked.set(0);
    }

    /// Record a write that left the text as `text`, with `new` the bytes it
    /// put there, over a text that `was_plain`.
    pub(in crate::value) fn wrote(
        &self,
        was_plain: bool,
        text: &[u8],
        new: std::ops::Range<usize>,
    ) {
        // The byte on each side, so a CR and an LF that now meet are seen.
        let seams = new.start.saturating_sub(1)..(new.end + 1).min(text.len());
        self.reset((was_plain && is_plain(&text[seams])).then_some(text.len()));
    }

    /// Forget what holds for one Unicode generation alone: a map, and a count
    /// that does not prove a text of `len` bytes plain.
    pub fn forget_generation(&self, len: usize) {
        self.reset(self.is_plain(len).then_some(len));
    }

    /// The offset and the size of the count, the one field an image file holds.
    pub(crate) fn count_extent() -> (usize, usize) {
        (
            std::mem::offset_of!(GraphemeCache, count),
            std::mem::size_of::<u32>(),
        )
    }
}
