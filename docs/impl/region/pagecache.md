# The page cache

<!-- audited: 2026-12-07 -->

Which pages the region page pool keeps when their region frees, and which it gives back to the OS.

Each thread's [page pool](../../../src/value/fiberheap/pagepool.rs) keeps the
pages of freed regions in one free list per size class. A claim pops a page
from the list of its class, and only an empty list costs an `mmap`. What a
recycled page holds is in [the region model](model.md). The lists share one
budget of bytes, which `--page-pool-max` sets. The default is 4 MiB.

## What a release keeps

The pool asks these questions of a released page in order, and the first that
applies decides.

| The released page | What the pool does |
|---|---|
| any page, under `--trace=guardfree` | guards it and leaks it ([diagnostics](diagnostics.md)) |
| a hydrated image page | unmaps it |
| larger than the largest size class | unmaps it |
| larger than the share cap, a quarter of the budget | unmaps it |
| fits in the budget | keeps it |
| fits once cached pages of larger classes go | unmaps those, largest class first, and keeps it |
| fits in no other way | unmaps it |

## Why small pages win

The base class carries the traffic. One region per value is the baseline, and a
region that holds one small value holds one base page. So a program claims and
releases a base page for each small value it makes in a region of its own.

A region that keeps allocating doubles its next page, up to 4 MiB. The last
pages of a large region are therefore the largest pages the pool sees, and the
ones least often claimed again. Once such pages fill the budget, every release
of a base page finds the budget full and every claim finds its list empty. Each
value then costs an `mmap`, a zero-fill fault and a `munmap`, until a claim of
a large class takes one of those pages back.

The share cap keeps one page from holding most of the budget. Under the default
budget it refuses every page above 1 MiB, which covers the last pages of the
largest regions. Eviction covers the pages under the share cap that fill the
budget together. It takes the largest class first, because that frees the most
budget per page.

Eviction never takes a page of the incoming page's own class or a smaller one.
A release that could only trade one page for another of the same class unmaps
the incoming page instead, and the cache stays as it was.
