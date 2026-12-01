# Region performance — merging and the cost model

<!-- audited: 2026-11-30 -->

This is the consumer's view of where region performance comes from and what you
can and cannot affect. The implementor's account of the page pool is in
[docs/impl/region/model.md](../impl/region/model.md) and the merge predicate in
[region/merging.md](../impl/region/merging.md).

## Correctness first, performance second — never the trade

Memory management here is **correct or it is broken**; performance is a separate
axis layered on top and may never buy speed with correctness. The baseline is one
region per value, each freed precisely: correct, and slow (a page per
allocation). Everything that makes it fast — chiefly *merging* — is an
optimization that preserves the same observable freeing behavior. So you never
have to reason about a fast-but-leaky mode versus a slow-but-safe mode: there is
one behavior, and the optimizations are invisible except in time and memory.

## Merging amortizes the per-region cost

A per-thread page pool with size classes hands pages to regions on demand and
reclaims them when a region's last reference dies; it can return excess pages to
the OS under pressure. One region per value, unmerged, would claim a page per
allocation — correct but expensive.

**Merging** collapses two regions into one when they provably share the same
demise point and the same cross-region reference topology. The merged region is
freed at the same moment its constituents would have been, so merging never
changes *when* memory is reclaimed — only *how many* distinct regions and pages
the run uses. This is where the bulk of region performance comes from: values
with coincident lifetimes share a region and amortize the per-region page cost.

Merging is monotonic: once two regions merge they stay merged. The compiler only
merges when it can prove lifetimes coincide, so a failure to merge costs
performance and **never** correctness — at worst a value's region is kept as long
as its own last use rather than shared, never freed too early.

## Recycling a page is free

A region's pages go back to a per-thread cache when the region dies, and the
next region claims them from there. Both directions are a free-list operation:
no system call, and nothing reads or writes the page. Making and freeing a
region allocate no memory either, because the store builds a new region out of
the entry a dead one left ([ownership](../impl/region/ownership.md)). `[a b]`
and `@[a b]` copy their arguments straight into the new region. So a
short-lived region costs what it writes.

The cache is bounded. Past that bound a released page is unmapped instead of
kept, which is where memory returns to the OS; a page inside the bound stays
resident because it is about to be handed out again. The implementor's account
is in [impl/region/model.md](../impl/region/model.md).

## A call into a stdlib wrapper claims no page when it grafts

The arithmetic and comparison wrappers are ordinary variadic Elle functions:
`+` is `(defn + [& args] …)`, and its two-operand arm is two number guards
around `%add`. The compiler grafts that arm in place of a call with two
operands, so `(+ a b)` builds no rest list and no closure, and claims no page
([grafting a call](../impl/graft.md)). Over two proven operands the guards go
too, and the call is the one `%add` instruction. Over unproven operands the
guards stay, and they allocate nothing either.

So a loop that allocates nothing claims no page per iteration, however it
spells its counting, its comparisons, its bit operations and its reads. A
counting loop over `<` and `+` whose bound is proven an int compiles to the
bytecode of the same loop over `%lt` and `%add`, so it takes the same time.
[region-loop-pages.lisp](../../tests/impl/region-loop-pages.lisp) pins the
pages such loops claim per iteration at zero, and the time the wrapper
spelling takes against the intrinsic one.

A call the graft declines allocates as a call does. `(+ a b c)` reaches the
general arm, whose `letrec` walker does not close, so the call stays. It builds
the three-cons rest list and the `letrec` closure, and each of those objects
is born in its own region, which owns a page. A rest list costs one page per
argument when the callee might keep a tail of it. When the callee only reads
it — counts it, tests it for empty, takes its first element, or splices it
into another call — the whole list shares one region and costs one page
([restlist](../impl/region/restlist.md) gives the rule). `+` hands its list to
the `letrec` helper that walks it, so it pays per argument.
[region-page-recycle.lisp](../../tests/impl/region-page-recycle.lisp) pins the
per-call page count of each shape, so the numbers above are measured rather
than asserted. [docs/intrinsics.md](../intrinsics.md) says when to spell the
op yourself.

## A literal in a function is built once

An immutable literal that a function or a loop reads is built once, when its
unit starts, not on each call or iteration. So `(= g "|")` and
`(has? |"|" "-"| g)` in a predicate claim no page per call, and take the time
the same predicate over a global takes.
[Hoisting constants](../impl/hoist.md) says which literals move.
[region-fn-literals.lisp](../../tests/impl/region-fn-literals.lisp) pins the
pages and the time for a function, and
[region-loop-literals.lisp](../../tests/impl/region-loop-literals.lisp) for a
loop.

## Passing arguments costs one pass over them

A call's region bookkeeping is linear in the number of arguments. Each argument
is classified once — which region it lives in — and retained or released once.
Nothing compares arguments against each other.

This holds for every calling convention, and the one that has to work hardest
for it is the tail call to a variadic callee. There the caller's reference to
each argument *moves* to the callee, the rest arguments land in a collected
list that took its own reference, and the moved-in reference is surplus. Only a
value that appears exactly once across the whole argument list may be released;
one that appears twice shares a single moved reference, and a second release
would free it out from under a live use. So the release step needs each
value's occurrence count — and it takes them from one counting pass, not from
comparing every argument with every other. A tail call that writes out 4000
arguments is a 4000-step operation, not a 16-million-step one
([apply-tail-linear.lisp](../../tests/impl/apply-tail-linear.lisp)).

A spliced call, `(apply f xs)` or `(f ...xs)`, moves nothing. Its arguments come
out of an array the calling convention owns, so the callee takes a reference of
its own to each, and no reference is surplus
([mechanism.md](../impl/region/mechanism.md)).

## What you can do

You do not control merging directly, but the same habits that make code clear
also make it cheap here:

- **Prefer immutable data.** Immutable values are fully statically tracked, merge
  freely, and never participate in the one leaking case (mutable cross-region
  cycles — see [semantics.md](semantics.md)).
- **Let values die where they're last used.** A value that escapes (into a
  long-lived container, a closure, a returned result) keeps its region alive for
  as long as it is reachable; that is the cost of escaping, and it is the same
  cost any memory system pays. Short-lived intermediates are freed promptly with
  no help from you.
- **Don't hand-pool or intern expecting a win.** The compiler already builds a
  literal in a function or a loop once per unit, so binding it to a name
  outside the function buys nothing. Any sharing you build yourself must keep
  the value reachable for as long as you use it (ordinary RC), never stash it
  somewhere "permanent."
