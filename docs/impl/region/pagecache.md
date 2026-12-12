# The page cache

<!-- audited: 2026-12-07 -->

Which pages the region page pool keeps when their region frees, and which it gives back to the OS.

Each thread's [page pool](../../../src/value/fiberheap/pagepool.rs) keeps the
pages of freed regions in one free list per size class. A claim pops a page
from the list of its class, and only an empty list costs an `mmap`. What a
recycled page holds is in [the region model](model.md). The lists share one
budget of bytes.

| Flag | Sets | Default |
|---|---|---|
| `--page-pool-max` | the floor: the budget a pool starts with, and never goes below | 4 MiB |
| `--page-pool-ceiling` | the most the budget grows to | 64 MiB, or the floor if that is larger |

A ceiling given below the floor is an error. A ceiling equal to the floor fixes
the budget.

A page the pool gives back costs an `mmap` and a zero-fill the next time its
class is claimed, in proportion to its length. The pool cannot know at a release
which class the program claims next. The debt decides at a release, growth
decides at a claim, and decay decides over a run of claims.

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
| fits in no other way | unmaps it, owes its class a page, and adds its length to the debt if a larger class holds a page |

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

## Growth

A claim whose class's list is empty maps a fresh page. When the pool owes that
class a page, the claim also grows the budget by one page of the class, up to
the ceiling, and the class is owed one page fewer. A class is owed at most the
ceiling's worth of pages.

A refusal followed by a fresh map of the same class is demand the budget could
have met. A program that keeps thousands of small values alive at once and then
frees them together returns more pages than the floor holds. With growth, the
next pass claims them back from the cache instead of mapping each one fresh.

A refusal alone grows nothing: a page released once and never claimed again
costs no budget.

## Decay

The pool counts claims. An interval lasts 1024 claims, or eight claims for each
base page the budget holds, whichever is more. An interval ends in decay when a
release found no room during it, or when the budget is above the floor. Each
class then unmaps the pages that no claim reached during the interval, oldest
first. That count is the fewest pages the class's list held at any point in the
interval. A page released during the interval is never part of it.

Decay above the floor lowers the budget by the bytes it unmapped, and never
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
