# Sending a region: the parcel

<!-- audited: 2026-12-20 -->

What a parcel holds, how a store detaches a sealed region into one, and how
another store attaches it.

[The send design](../send.md) owns the argument, and [the walk](walk.md) owns
the sealed region a parcel starts from.

## What a parcel holds

```rust
pub struct Parcel {
    root: Value,                            // an immediate, or a pointer into `region`
    region: Option<Detached>,               // none when the root is an immediate
    names: Vec<Box<str>>,                   // spellings, for the receiver's memo
    default_traits: Vec<(SlotAddr, HeapTag)>,
    carried: Vec<(SlotAddr, Carried)>,
}
```

`Detached` is a region's pages with their cursors, its destructor and
reference lists, and its object count. Only the region store builds one and
only the region store takes one apart. `SlotAddr` is the address of a slot
inside those pages, as a type of its own. A parcel is not `Clone`.

A `Carried` is the Rust-side object of one carried value, and what the value's
traits slot crosses as: nothing, the copy of a user table, or the tag of a
default traitset.

A parcel is `Send` by this argument, which the `unsafe impl` states:

- It owns every page it names, and no store indexes them.
- Every pointer in its lists and every `SlotAddr` points into those pages.
- No object in those pages owns memory outside them, which the detach checks.
- Every carried object is `Send` by its own type.

Dropping a parcel discards its pages ([the page cache](../region/pagecache.md))
and drops its carried entries. No destructor runs, because its pages hold none.

## Seal

`Parcel::seal` takes the heap, the display memo and a root.

1. An immediate root makes a parcel with no region. The move policy answers
   for the immediate alone, and a symbol or a keyword leaves its spelling in
   the name table.
2. Otherwise it runs `seal` under the move policy into a fresh scratch region.
3. It stages each carried receiver's buffer, and commits every carried
   channel's phase ([channels](channels.md)).
4. It detaches the scratch region.

A refusal at step 2 or 3 frees the scratch region and changes no channel.

A send that holds its root's only reference tries `Parcel::detach_owned`
first, which detaches the root's own region with no copy
([detach in place](detach.md)).

## Detach

`RegionStore` gains `detach_region`, beside the free in
[regionstore.rs](../../../src/value/fiberheap/regionstore.rs). It asserts what
sealing promised, then moves the region out:

| Assertion | Why |
|-----------|-----|
| the region is counted, at one reference | the caller holds the only one |
| it owns no child and no owner owns it | a forest member is reclaimed by its owner |
| its outgoing and incoming edge tables are empty | every reference is a self-edge |
| it is no hydrated image | a file-backed page belongs to its mapping |
| no listed object owns Rust-heap memory | the parcel runs no destructor |

The last row reads a third exhaustive predicate beside `needs_drop` in
[dropsafety.rs](../../../src/value/fiberheap/dropsafety.rs). It names the
variants that own memory outside region pages: an external, a fiber, a thread
handle, an FFI signature and an FFI type descriptor. A new variant fails to
compile until it answers.

Then the store takes the entry out of its table, and the pool hands over its
pages and lists. The store bumps the id's generation, returns the id to the
free list, and keeps the emptied entry for the next region. The heap's object
count drops by the region's. No page goes to the page pool.

A pointer the sender kept into a detached page is stale. Its page still maps
and carries another store's stamp after the attach, so the sender's debug
check cannot name it. The walk hands out no such pointer: the scratch region
is its own, and only the parcel holds the root. A detach in place moves a region
only where the call that moved the sender's reference was its last use.

## Attach

`Parcel::attach` takes the receiving heap and its display memo, and answers the
root with the region at one reference, the caller's.

1. Resolve the receiver's default traitset for each tag the parcel names. A
   heap with no table for one refuses, and the parcel drops.
2. Replay the name table into the memo.
3. Mint a region and hand the pages to its pool. The pool stamps each page
   header with its own region id and stamp, keeps each page's cursors, and takes
   the two object lists and the count. The heap's object count rises.
4. Build each carried value on this thread and write it into its reserved slot.
   The slot joins the destructor list and counts as an object of the region.
5. Write each default traitset into its slot, count the reference, and record
   the edge from the new region, as hydration does for a reconstructed value
   ([hydration](../image/hydration.md)). A carried value's traits slot takes
   its default traitset the same way.

A parcel with no region skips steps 3 to 5 and answers the immediate.

Step 3 is `adopt_image` in
[regionpool/image.rs](../../../src/value/fiberheap/regionpool/image.rs)
without the interval: a parcel's pages are scattered, so a pointer into one
resolves through its stamped header. Both paths share the stamping. Every
store reads the same page-size floor from the global configuration, which the
header walk starts from, and the attach asserts no page is smaller.

The attached region is an ordinary counted region. A mutable store in it grows
into pages the region claims afterward. Its free releases the default-traits
edges through the cascade, and runs the destructor of each carried value.

## What each side pays

| Side | Cost |
|------|------|
| sender | one copy of the graph, and one page claim per page of it |
| receiver | one header stamp per page, one slot write and one count per default traitset, one object per carried value |

A default traitset is one entry per collection in the message, so the
receiver's work is linear in objects. It allocates nothing for them. A detach
in place costs the sender one read of each object in the region, and no page
claim ([detach in place](detach.md)).

## The counters

A detached region is neither freed nor leaked, and an attached one was never
minted by an allocation. So `arena/detaches` and `arena/attaches` count them
beside the frees ([diagnostics](../region/diagnostics.md)).

A region enters a heap when an allocation materializes it or an attach builds
it, and it leaves by a free, a detach or the teardown. So across a window that
tears nothing down, the change in `arena/region-count` is the regions
materialized, plus `attaches`, less `region-frees` and `detaches`. The
`backed_bytes` gauge counts a page from its claim to its discard, whichever
thread holds it ([the page cache](../region/pagecache.md)).

## Where the code lands

| File | Change |
|------|--------|
| new, under `src/image` | `Parcel`, `Carried`, seal and attach |
| new, beside the walk in `src/image/dump` | the carried arm, which reserves a slot and records the entry |
| new, beside [regionstore.rs](../../../src/value/fiberheap/regionstore.rs) | `detach_region`, `attach_region` |
| new, beside [regionpool.rs](../../../src/value/fiberheap/regionpool.rs) | `Detached`, the reserved slot, and handing over and taking pages and lists |
| [dropsafety.rs](../../../src/value/fiberheap/dropsafety.rs) | the third predicate |
| new, beside [region.rs](../../../src/value/fiberheap/region.rs) | the heap's wrappers, which move the object count |
| [counters.rs](../../../src/value/fiberheap/regionstore/counters.rs) | the detach and attach counters |
