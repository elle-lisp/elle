// audited: 2026-12-20
//! Gauges for heap page claims and process-wide region backing mappings.
//!
//! docs/impl/region/diagnostics.md
//! docs/impl/region/pagecache.md

use crate::primitives::ctx::NativeCtx;
use crate::primitives::def::{RegionEffect, RetType};
use crate::signals::Signal;
use crate::value::fiber::{SignalBits, SIG_OK};
use crate::value::Value;

/// (arena/page-claims) — pages claimed from the heap's page pool, monotonic.
///
/// The page dimension the object and region gauges do not show: regions never
/// share pages, so a shape can hold its object count flat and still claim a
/// page per call. A delta across a fixed window is that shape's page cost
/// (docs/impl/region/model.md).
pub(crate) fn prim_arena_page_claims(
    ctx: &mut NativeCtx<'_>,
    _args: &[Value],
) -> (SignalBits, Value) {
    let claims = ctx.heap_mut().page_claims();
    (SIG_OK, Value::int(claims as i64))
}

/// (arena/page-bytes) — the bytes of the pages claimed from the heap's page
/// pool, monotonic. A slope across two input sizes reads what a shape copies
/// (docs/impl/region/diagnostics.md).
pub(crate) fn prim_arena_page_bytes(
    ctx: &mut NativeCtx<'_>,
    _args: &[Value],
) -> (SignalBits, Value) {
    let bytes = ctx.heap_mut().page_bytes();
    (SIG_OK, Value::int(bytes as i64))
}

/// (arena/mapped-bytes) — current bytes in region backing mappings.
pub(crate) fn prim_arena_mapped_bytes(
    _ctx: &mut NativeCtx<'_>,
    _args: &[Value],
) -> (SignalBits, Value) {
    let bytes = crate::value::fiberheap::mapped_bytes();
    (SIG_OK, Value::int(bytes as i64))
}

/// (arena/mapping-count) — current number of region backing mappings.
pub(crate) fn prim_arena_mapping_count(
    _ctx: &mut NativeCtx<'_>,
    _args: &[Value],
) -> (SignalBits, Value) {
    let count = crate::value::fiberheap::mapping_count();
    (SIG_OK, Value::int(count as i64))
}

primitive! {
    "debug/arena-page-claims" => prim_arena_page_claims {
        ret: RetType::Int,
        signal: Signal::ambient_errors(),
        doc: "Return pages claimed from the heap's page pool (monotonic, never decremented on release).",
        category: "debug",
        example: "(debug/arena-page-claims)",
        aliases: &["arena/page-claims"],
        effect: RegionEffect::Immediate,
    }
    "debug/arena-page-bytes" => prim_arena_page_bytes {
        ret: RetType::Int,
        signal: Signal::errors(),
        doc: "Return the bytes of the pages claimed from the heap's page pool (monotonic, never decremented on release).",
        category: "debug",
        example: "(debug/arena-page-bytes)",
        aliases: &["arena/page-bytes"],
        effect: RegionEffect::Immediate,
    }
    "debug/arena-mapped-bytes" => prim_arena_mapped_bytes {
        ret: RetType::Int,
        signal: Signal::ambient_errors(),
        doc: "Return the bytes of every mapping the region page pools made across the process: chunks, pages with a mapping of their own, and image pages. A chunk is never unmapped, so this does not fall when a page is discarded.",
        category: "debug",
        example: "(debug/arena-mapped-bytes)",
        aliases: &["arena/mapped-bytes"],
        effect: RegionEffect::Immediate,
    }
    "debug/arena-mapping-count" => prim_arena_mapping_count {
        ret: RetType::Int,
        signal: Signal::ambient_errors(),
        doc: "Return the number of mappings the region page pools made across the process, which is not the number of OS VMAs. Each chunk and each page with a mapping of its own, image pages included, counts once.",
        category: "debug",
        example: "(debug/arena-mapping-count)",
        aliases: &["arena/mapping-count"],
        effect: RegionEffect::Immediate,
    }
}
