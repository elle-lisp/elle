# fiberheap

<!-- audited: 2026-12-20 -->

The per-VM heap: the physical region allocator, its page cache, and the two ways a region is reclaimed.

One `FiberHeap` serves each VM and all of that VM's fibers, and every
allocation names its heap and its region through `arena`.
[The region memory model](../../../docs/impl/region/model.md) holds the design,
and [ownership](../../../docs/impl/region/ownership.md) the two ways a region
is reclaimed.

## What the heap does

- It owns the `RegionStore`, which maps a physical region id to a
  `RegionEntry`: the region's pages, its `Reclaim` typestate, its owned
  children, and its outgoing and incoming edge tables. It keeps a bounded
  number of dead regions' entries to build the next regions out of.
- It allocates `HeapObject`s, `RegionSlice` data, and the unwritten room a
  growing slice claims ([grow.rs](../../lir/build/grow.rs)) into a named
  region.
- It reclaims a region one of two ways. A `Counted` region frees when its
  count reaches zero, and the cascade follows. An `Owned` region frees in its
  owner's subtree drop. `Reclaim` holds one or the other, so a region cannot
  be both owned and counted.
- It records every cross-region reference when the reference is made, in
  `outgoing`, so a free walks an edge table and never scans heap content.
- It resolves a pointer to its region: through the interval table for a
  hydrated image, and through the page-base walk for every other page. The
  region the walk names confirms the page base in its set of page bases, so a
  resolution costs the same however many regions and pages the heap holds.
- It runs destructors, and stamps and checks each page's identity.
- It moves a sealed region out of the store into a parcel, and builds a
  region from a parcel's pages ([parcel](../../../docs/impl/send/parcel.md)).

| Module | Role |
|--------|------|
| [mod.rs](mod.rs) | `FiberHeap`: the store, the counts, and the instance's own trait tables, root region and code holds; and the process-wide [page gauges](../../../docs/impl/region/pagecache.md) |
| [region.rs](region.rs) | The `FiberHeap` methods that allocate into, count, adopt and inspect the store |
| [custom.rs](custom.rs) | The `with-allocator` stack, and the teardown `clear` and `Drop` share |
| [dropsafety.rs](dropsafety.rs) | The three per-tag tables: which variants need `Drop`, which hold `Value`s, and which own memory outside their pages, which a detach refuses |
| [parcel.rs](parcel.rs) | The `FiberHeap` methods that detach a sealed region and attach a parcel's pages |
| [regionstore.rs](regionstore.rs) | `RegionStore` and `Reclaim`, with the minting, counting, forest, pointer, free, mint-scope, hydration and parcel code under `regionstore/` |
| [regionpool.rs](regionpool.rs) | `RegionPool`: one region's pages and cursors, with the page header, the image layout and a parcel's pages under `regionpool/` |
| [pagepool.rs](pagepool.rs) | `PagePool`: the claim and release paths, with the cache, the chunks and the page mapping under `pagepool/` |
| [freelog.rs](freelog.rs) | The `--trace=free` log that names the free behind a stale read |
| [census.rs](census.rs) | The `--trace=census` heap census after boot ([sealing](../../../docs/impl/image/sealing.md)) |

## Page layout

Each region owns its pages alone. A page begins with a 16-byte header: the
`region_id`, the `PageStamp { generation, store }`, and a `size_tag` that
holds a 24-bit `PAGE_MAGIC` over `log2` of the page size. `HeapObject` slots
bump up from the header, and inline data bumps down from the top of the page.

A page is aligned to its own size, so `header_of_page_ptr` masks a pointer
down by each power-of-two size until a `size_tag` validates. No object slot
covers the first `HEADER_SIZE` bytes at a `base_page` boundary inside a page,
and the allocator writes those bytes zero.
[Generations](../../../docs/impl/region/generations.md) holds why the magic,
the ownership check and that skip make the walk sound.

A hydrated image region's pages tile one interval, which its pool records.
The store's interval table lists each such region with its interval, and
`region_of_ptr` and `owning_region` read it before the walk. So a pointer into
an image never reads a page header, and a pointer outside the table's hull
leaves the table after one range check
([hydration](../../../docs/impl/image/hydration.md)).

## Generations

`RegionStore` keeps a generation for each physical id, and bumps it on every
path that gives up the id's pages: `release_pages`, which both a free and
`teardown_all` reach, and `detach_region`. A pool stamps each page it claims
with `(generation, store_id)`, and an attached page takes the stamp of the
region that attaches it. `region_of_ptr`, behind `arena::region_of`, compares
the stamp to the counter in a debug build and panics on a mismatch, at the
read itself. The store id scopes the comparison, so a page another store
claimed is never checked. The cascade resolves pointers through
`owning_region`, which reads no generation.

## Invariants

1. `RegionPool::teardown` runs the destructors in reverse allocation order,
   then returns the pages to the `PagePool`.
2. `needs_drop`, `holds_value_refs` and `owns_outside_pages` have no
   wildcard arm, so a new `HeapTag` does not compile until all three decide.
3. A minted id never names a live region. `new_runtime_region` skips an id
   with a live entry, because static-slot ids overlap the mint range.
4. Generations only rise within a store. A page's stamp is written when a
   region claims it, hydrates it or attaches it.
5. Id 0 is no region, and `RuntimeRegion` cannot hold it. Id 1 is reserved and
   never minted. Minting starts at 2, so every live region can be reclaimed.
6. The page body belongs to the region, and the header to the pool.
   `PagePool::claim` hands out a recycled page untouched, and the claimant
   writes every slot before anything reads it. Only `--trace=scrub` blanks
   what a dying region wrote, and it leaves the header alone. So a claim is a
   free-list pop, and a cached page keeps the stamp invariant 4 depends on.
7. An interval names a live region. A hydrated region's interval lives on its
   pool and leaves with its pages, so a recycled id starts without one. The
   store removes the region from the interval table when it releases the
   pages, and recomputes the hull from the entries left.
8. A pool's set of page bases holds the base of every page it claimed or
   attached, and nothing else. A hydrated image's pages stay out of it, because
   the interval table answers for them. `teardown` and `hand_over` empty it.
