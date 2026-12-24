// audited: 2026-12-24
//! The view constructors: a string or bytes header over another value's payload with no copy, or a copy when short.
//!
//! docs/impl/values.md
//! docs/impl/graphemes.md

use super::lbytes;
use crate::hir::region::RuntimeRegion;
use crate::primitives::traitregistry::default_traits_for;
use crate::value::heap::{HeapObject, HeapTag};
use crate::value::repr::INLINE_MAX;
use crate::value::store::GraphemeCache;
use crate::value::FiberHeap;
use crate::value::Value;

/// An `LBytes` header in `region` over `backing`, with no copy: a view
/// (docs/impl/values.md). `backing` is the payload of a string or bytes
/// resident in a region of `heap`. The alloc-time scan records that region as
/// a cross-region reference when it is not `region`, so the source outlives
/// the view. A backing of [`INLINE_MAX`] bytes or fewer is copied into
/// `region` instead, because it may be an inline string's, whose bytes lie in
/// a copy of its value rather than in any region (docs/impl/inline.md).
#[inline]
pub(crate) fn bytes_view(heap: &mut FiberHeap, backing: &[u8], region: RuntimeRegion) -> Value {
    if backing.len() <= INLINE_MAX {
        let copy = heap.alloc_region_slice_in_region::<u8>(backing, region);
        return lbytes(heap, copy, region);
    }
    lbytes(heap, view_slice(backing), region)
}

/// An `LString` header in `region` over `backing`, a view as [`bytes_view`]
/// is, for a caller that has just read all of `backing`. A backing that fits an
/// inline string is one, and holds a copy.
#[inline]
pub(crate) fn string_view(heap: &mut FiberHeap, backing: &str, region: RuntimeRegion) -> Value {
    let cache = |text: &str| GraphemeCache::scanned(text.as_bytes());
    string_header(heap, backing, cache, region)
}

/// A [`string_view`] over text cut from another string between graphemes, which
/// holds `count` of them, when that is known. It reads none of `backing`, so a
/// walk that cuts one grapheme at a time costs nothing for the rest.
#[inline]
pub(crate) fn string_cut(
    heap: &mut FiberHeap,
    backing: &str,
    count: Option<usize>,
    region: RuntimeRegion,
) -> Value {
    string_header(heap, backing, |_| GraphemeCache::counted(count), region)
}

/// The inline copy of `backing`, or a header over it with the cache `cache`
/// answers.
#[inline]
fn string_header(
    heap: &mut FiberHeap,
    backing: &str,
    cache: impl FnOnce(&str) -> GraphemeCache,
    region: RuntimeRegion,
) -> Value {
    if let Some(inline) = Value::inline_string(backing) {
        return inline;
    }
    let traits = default_traits_for(heap, HeapTag::LString);
    heap.alloc_in_region(
        HeapObject::LString {
            s: view_slice(backing.as_bytes()),
            graphemes: cache(backing),
            traits,
        },
        region,
    )
}

/// The slice header a view carries: the backing's own address, or no backing
/// at all for an empty one, whose dangling pointer no scan may resolve.
fn view_slice(backing: &[u8]) -> crate::value::region_slice::RegionSlice<u8> {
    if backing.is_empty() {
        return crate::value::region_slice::RegionSlice::empty();
    }
    debug_assert!(
        u32::try_from(backing.len()).is_ok(),
        "a view's length must fit the slice header"
    );
    // SAFETY: `backing` is readable for its length, and it lies in a region's
    // pages (see `bytes_view`), which the edge the alloc scan records keeps
    // alive for as long as the header is.
    unsafe {
        crate::value::region_slice::RegionSlice::from_raw(backing.as_ptr(), backing.len() as u32)
    }
}
