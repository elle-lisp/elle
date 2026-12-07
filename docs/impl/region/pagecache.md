# The page cache

<!-- audited: 2026-12-07 -->

Which pages the region page pool keeps when their region frees, and which it gives back to the OS.

Each thread's [page pool](../../../src/value/fiberheap/pagepool.rs) keeps the
pages of freed regions in one free list per size class. A claim pops a page
from the list of its class, and only an empty list costs an `mmap`. What a
recycled page holds is in [the region model](model.md). The lists share one
budget of bytes, which `--page-pool-max` sets. The default is 4 MiB.

A page the pool gives back costs an `mmap` and a zero-fill the next time its
class is claimed, in proportion to its length. The pool cannot know at a release
which class the program claims next. Two rules keep it from holding the wrong
pages for long: the debt, at a release, and decay, over a run of claims.

## What a release keeps

The pool asks these questions of a released page in order, and the first that
applies decides.

| The released page | What the pool does |
|---|---|
| any page, under `--trace=guardfree` | guards it and leaks it ([diagnostics](diagnostics.md)) |
| a hydrated image page | unmaps it |
| larger than the largest size class, or than the budget | unmaps it |
| fits in the budget | keeps it |
| fits once a cached page of a larger class goes, and the debt covers that page | unmaps that page, pays its length out of the debt, and keeps the released page |
| fits in no other way | unmaps it, and adds its length to the debt if a larger class holds a page |

When the debt covers pages of several larger classes, the pool unmaps one page
of the largest of them. One page of a larger class always makes room, because
it is at least twice the length of the released page.

## The debt

The debt counts the bytes the pool unmapped at a release when unmapping a larger
page instead would have made room. The pool evicts a page only once the debt
covers its length. So a page the program claims on every pass stays cached
until refusals have cost as much as losing it would. The pool also never evicts
more bytes than it refused.

Eviction never takes a page of the released page's own class or a smaller one.
A trade within one class gains nothing. A region releases its pages smallest
first, so evicting smaller pages for its larger ones would unmap the pages its
next build claims first.

No class is barred by its size. A program that rebuilds a large value on every
pass claims the same large pages each time, and the cache serves them.

## Decay

The pool counts claims, and every 1024 claims end an interval. An interval in
which the pool refused a released page for lack of room ends in decay. Each
class then unmaps the pages that no claim reached during the interval, oldest
first. That count is the fewest pages the class's list held at any point in the
interval. A page released during the interval is never part of it.

Without decay, a page that no claim takes holds its share of the budget for the
rest of the run. That happens to the last pages of a large region that dies
once, and to the base pages of a burst of small values. Every release then finds
the budget full, and the debt never evicts a page of a smaller class.

An interval with no such refusal ends with the cache as it is. A stale page
costs nothing until the budget is full. A program's phases also differ in how
many pages of a class each one claims, so a page one interval left alone is
often one the next interval claims.

The interval counts claims rather than time. The pool runs no timer, and a pool
that sees no claims has no traffic to serve. Decay leaves the debt as it is.
