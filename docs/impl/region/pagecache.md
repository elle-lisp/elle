# The page cache

<!-- audited: 2026-12-20 -->

Which pages the region page pool keeps when their region frees, and which it gives back to the OS.

Each heap's [page pool](../../../src/value/fiberheap/pagepool.rs) keeps the
pages of freed regions in one free list per size class. A claim pops a page
from the list of its class. What a recycled page holds is in
[the region model](model.md). The lists share one budget of bytes.

| Flag | Sets | Default |
|---|---|---|
| `--page-pool-max` | the floor: the budget a pool starts with, and never goes below | 4 MiB |
| `--page-pool-ceiling` | the most the budget grows to | 64 MiB, or the floor if that is larger |

A ceiling given below the floor is an error. A ceiling equal to the floor fixes
the budget.

## Chunks

On Linux, a cache miss for a page of 4 MiB or less takes the page from a chunk.
A chunk is one anonymous mapping of 64 MiB, made with `MAP_NORESERVE`, and the
process never unmaps it. So a program that holds many small regions live makes
one Linux virtual memory area per chunk, not one per page.

The process keeps one free list of chunk pages per size class, which every
thread shares. A miss pops a page of its class from that list. When the list is
empty, the miss takes the next page-aligned range of the newest chunk, and maps
a new chunk when that one is full. A chunk page keeps its size class for the
life of the process.

The pool discards each page it does not keep. A discarded chunk page drops its
frames with `MADV_DONTNEED` and joins the free list of its class. If the kernel
refuses, the pool zeroes the page in place. Either way the page's memory goes
back to the OS, and its address stays mapped.

A chunk page carries no link to the heap or the thread that claimed it. A page
that moves in a parcel ([the parcel](../send/parcel.md)) is discarded by the
thread that drops it, with no call back to the thread that claimed it. Address
space costs no memory until a page is touched, so a chunk never gives its range
back. The process maps chunks one at a time as demand grows, because
`RLIMIT_AS` and strict overcommit charge a mapping in full, touched or not.

Every other page has a mapping of its own: a page over 4 MiB, an image page, a
page claimed under `--trace=guardfree`, and every page on another OS. A discard
of such a page unmaps it.

| Gauge | Counts | Falls when |
|---|---|---|
| `(arena/mapped-bytes)` | the bytes of every mapping the pools made: chunks, own mappings and image pages | the pool unmaps a page with a mapping of its own |
| `(arena/mapping-count)` | those mappings, a chunk as one | the same |
| `elle::value::fiberheap::backed_bytes` | the bytes of every page no pool has discarded: in a region, in a cache or in a parcel | the pool discards a page |

The three gauges read the whole process, and a guarded page stays counted in
each. They read neither RSS nor the kernel's count of virtual memory areas. The
cache budget counts the pages held for untouched reuse, which `backed_bytes`
includes.

Run the [row diagnostic](../../../tests/impl/gauge/module-mappings.lisp) with
`elle tests/impl/gauge/module-mappings.lisp` to sample the mapping count before
and after a module converts keyword-keyed rows to string-keyed rows. On Linux,
expect the increase to be a few chunks, whatever the row count. The diagnostic
reports the ratio without imposing a platform bound.

## What a release keeps

The pool asks these questions of a released page in order, and the first that
applies decides.

| The released page | What the pool does |
|---|---|
| any page, under `--trace=guardfree` | guards it and leaks it ([diagnostics](diagnostics.md)) |
| a hydrated image page | unmaps it |
| larger than the largest size class, or than the budget | discards it |
| fits in the budget | keeps it |
| fits once a cached page of a larger class goes, and the debt covers that page | discards that page, pays its length out of the debt, and keeps the released page |
| fits in no other way | discards it, owes its class a page, and adds its length to the debt if a larger class holds a page |

When the debt covers pages of several larger classes, the pool discards one page
of the largest of them. One page of a larger class always makes room, because
it is at least twice the length of the released page.

## The debt

The debt counts the bytes the pool discarded at a release when discarding a larger
page instead would have made room. The pool evicts a page only once the debt
covers its length. So a page the program claims on every pass stays cached
until refusals have cost as much as losing it would. The pool also never evicts
more bytes than it refused.

Eviction never takes a page of the released page's own class or a smaller one.
A trade within one class gains nothing. A region releases its pages smallest
first, so evicting smaller pages for its larger ones would discard the pages its
next build claims first.

No class is barred by its size. A program that rebuilds a large value on every
pass claims the same large pages each time, and the cache serves them.

## Growth

A claim whose class's list is empty takes a page from the backing allocator.
If the class is owed a page, the claim pays that page back and grows the budget
by its length, up to the ceiling. A class is owed at most the
ceiling's worth of pages.

A refusal followed by a cache miss of the same class is demand the budget could
have met. A program that keeps thousands of small values alive at once and then
frees them together returns more pages than the floor holds. With growth, the
next pass can claim more pages from the cache.

A refusal alone grows nothing: a page released once and never claimed again
costs no budget.

## Decay

The pool counts claims. An interval lasts 1024 claims, or eight claims for each
base page the budget holds, whichever is more. An interval ends in decay when a
release found no room during it, or when the budget is above the floor. Each
class then discards the pages that no claim reached during the interval, oldest
first. That count is the fewest pages the class's list held at any point in the
interval. A page released during the interval is never part of it.

Decay above the floor lowers the budget by the bytes it discarded, and never
below the floor. So a budget that grew for one phase of a program returns to
the floor once the program stops claiming those pages.

Without decay, a page that no claim takes holds its share of the budget for the
rest of the run. That happens to the last pages of a large region that dies
once, and to the base pages of a burst of small values. Every release then finds
the budget full, and the debt never evicts a page of a smaller class.

At the floor, an interval with no refusal ends with the cache as it is. A stale
page costs nothing there until the budget is full. A program's phases also
differ in how many pages of a class each one claims, so a page one interval left
alone is often one the next interval claims.

The interval grows with the budget, because a program reaches its cached pages
at the pace of its own passes. A pass that claims each of eight thousand cached
pages once, among other claims, spans far more than 1024 claims.

The interval counts claims rather than time. The pool runs no timer, and a pool
that sees no claims has no traffic to serve. Decay leaves the debt as it is.
