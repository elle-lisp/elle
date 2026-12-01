# A borrowing container handed on

<!-- audited: 2026-11-30 -->

Hand-built units in which a borrowing container keeps its class through a block parameter and through a call that returns it itself.

[Borrowing](borrowing.md) states the Borrowing container rule, and its module
holds `classed`, which each unit below reads. [Call](call.md) derives the pass
or the read that a call at an itself parameter gives.

In `pb`, both arms hand the borrowing `a` to `r`, so `r` is borrowing, and the
pop at step 6 reads `e` out of it. Nothing releases `e`, and `r` is released
after its use at step 8.

In `ik`, `a` is used after the call to `id`, so `r` is read out of `a`
([call](call.md)) and is the same container. `r` is borrowing, so the pop at
step 4 reads `e` out of it, and `a` waits for the use of `e` at step 6.
