# Reassigned mutable bindings are 1-slot containers

<!-- audited: 2026-12-30 -->

Implementation-facing: how the solver and lowerer handle a binding that is
reassigned over its lifetime. This specializes Rule 5's mutable-container
treatment (see [rules.md](rules.md)) to a single slot.

A binding that is reassigned (`assign` / `set-cell`) holds different values
over time, so no single static program point names "the value's last use". A
static last-use release routed through the binding's slot is a category error.
The slot's occupant at the release point is whatever was stored *last*, not the
value whose region the release names (the read-time mistarget UAF). The model
is instead Rule 5's mutable container, specialized to one slot. **The cell
holds exactly one reference to its current content, released by
drop-on-overwrite**: the displaced value's demise is the overwrite, where the
slot still names it. The binding's scope demise (fn-local) or the file-letrec
frame teardown (module scope) releases the final value, which no store
overwrites.

How the cell *sources* that one reference splits by scope, because it must
agree with which of the value's ordinary decrefs are suppressed:

- **Module scope (the cell ADOPTS a fresh allocation and COUNTS a call
  result).** The init is stored uncounted at the define, so its region's
  ordinary decref is suppressed (`suppressed_decref_regions`) and
  drop-on-overwrite is its release. The file-letrec frame teardown releases a
  final value no store displaces, so the cell emits no content drop. What the
  cell takes for a STORED value turns on its producer.

  A fresh local allocation is DONATED: its region's ordinary decref is
  suppressed too, the lowerer emits no incref-on-store, and drop-on-overwrite is
  that single reference's one release. The sites are `donated_overwrite_sites`.
  An incref-on-store here would be unbalanced (born + store − overwrite = +1),
  holding every displaced prior to teardown (`runtime::tests::reassign_toplevel_prior_release_is_bounded`).

  A CALL RESULT takes the counted store, exactly as fn-local content does: the
  lowerer increfs on store, and the stored region keeps its ordinary decref,
  pinned to the store site. A call result's region is a runtime fact: the
  callee's own, or one a counted read aliased. The cell cannot claim it by name,
  so it counts a reference against the value. The producer's release through the
  ANF temp's slot consumes the callee's reference. The cell is recorded in
  `cell_containers` without a content drop, the entry that carries the
  store-site pin and the binding-chain hold-back (below). Suppressing the
  producer's release beside the counted store leaves the cell's reference with
  no balancing release: +1 per store, one region per trip of a loop
  (`runtime::tests::reassign_toplevel_call_result_prior_release_is_bounded`).
  The pins are [region-reassign-callresult-store.lisp](../../../tests/impl/region-reassign-callresult-store.lisp),
  [region-hof-tail-return-uaf.lisp](../../../tests/impl/region-hof-tail-return-uaf.lisp), and the measured
  shape, [region-toplevel-reassign-loop.lisp](../../../tests/impl/region-toplevel-reassign-loop.lisp).

  A value READ OUT OF A CELL takes the counted store too. The read borrows the
  reference the cell keeps, so the store has no producer reference to adopt, and
  a donated store's drop-on-overwrite would release the cell's. Whatever region
  the walk names for such a value, the read took no reference of it. So the
  store's value expression decides it, not the regions the value carries. The
  pin is
  `region::infer::tests::reassign::toplevel::toplevel_store_of_a_cell_read_is_counted`.
- **Fn-local (the cell takes a COUNTED reference).** A fn-local cell's scope
  *exits*, so its final content has no teardown to fall back on and the cell
  needs a release of its own, which means a reference of its own. The compiler
  therefore suppresses at most the init region's decref. The init is stored
  uncounted at the define, so drop-on-overwrite is its release. Where another
  binding names that same value, the init takes a counted store as well, and the
  suppression goes away with the donation ("What the cell donates", below). The
  lowerer **increfs on store** for every assign, whatever produced the value.
  Drop-on-overwrite releases that one reference for each displaced prior, and the
  **content drop** releases it for the final one. These are the two channels a
  container's holding needs, recorded per binding in
  `RegionInfo::cell_containers`. A cell
  that forwards its final content into a second cell hands that second channel
  over with it ("A chain of forwarding edges", below).

  The producer's reference is a *separate* claim, and it is dead at the store:
  from there on the cell's own reference keeps the value alive. So each stored
  value's region is released at its **store site**, pinned there exactly as a
  returned value's is pinned to its `Return`. Two facts make the pin necessary.
  ANF names the stored value in a `let` nested inside the assign, so the
  structural last use is *before* `lower_assign` increfs and stores it. And the
  binding-chain extension would otherwise carry the release out to the cell's
  last use. That is one release for a region that, in a loop, names a different
  runtime value every iteration, so every value but the last keeps a reference
  nobody drops.

  **The store site is the store that took THAT value.** A cell records one entry
  per store, the site and the regions of the value stored there, so the pin
  follows the value (`CellStore`). Reading the stores as one set instead pins
  every value at the cell's *last* store, a point the earlier value's path need
  not reach. Two `assign`s in mutually exclusive arms of a branch inside a loop
  are the ordinary shape: the first arm's value is pinned in the second arm. An
  iteration that takes the first arm again then displaces the previous value
  from its own ANF slot before the pin ever runs, stranding one region per repeat
  ([region-cell-arm-store.lisp](../../../tests/impl/region-cell-arm-store.lisp)).
  Where several stores take one value, each of them pins it, and the latest
  wins, the pin rule being a maximum. When the latest sits in one arm of a
  branch, the release moves out to the branch, so a path that skips that store
  still runs it ([window.md](window.md)).

  Because no release does double duty, the accounting is per-value in every
  shape: born `+1`, store `+1`, then either the overwrite or the content drop
  `−1` and the store-site producer release `−1`.

The two halves claim *different* references, so a binding must land in exactly one
of them. Landing in both suppresses the assign-value region's ordinary decref (the
module-scope half) while still emitting the counted store (the fn-local half). The
producer's reference then has no release channel, and the cell strands one region
per assignment. **The scope split is therefore structural**: the walk's lambda
depth at the reassignment site decides module scope or fn-local, so every visit to
that site must agree on the depth. The solver re-walks an inlinable callee's body
at the call site to discover the cross-region edges buried inside it
(`try_inline_call`). That re-walk enters a `Lambda`'s body directly, so it carries
**that lambda's** depth for its duration and reads the same classification the
structural walk reads. The same depth gates the compiled-capture-cell mints
(`Begin`/`Let`/`Letrec` emit a `MakeCaptureCell` only outside a lambda). That is
why the fact belongs to the depth rather than to a per-recording re-walk guard.

**Where the content drop lands.** It is a value route through the cell's own
slot. Which value the cell holds at that point is a runtime fact, and loading the
slot reads exactly that (`nil` for a cell never written, whose release is a
no-op). This is the one place a reassigned binding's slot *is* a release route.
The reason is that the release names the slot's **current** occupant rather than
some earlier value whose region the compiler picked. A release aimed at a
specific region must still refuse the slot ("a mutated slot is not a release
route", below).

The point must **post-dominate every access**, because the cell holds one
reference whichever path stored it. A drop only some paths reach leaks on every
other one, and a drop inside a loop the cell outlives frees what a later
iteration reads. The point is seeded at the cell's last access: the latest of its
reads, of the node **covering** its writes, and of the loop it is carried across.
The seed is then hoisted outward until nothing partial encloses it. Every step
is a max rather than a move, because a loop's parameters stay readable past the
loop (`(while … (assign acc …)) acc`).

A single write is its own covering node. Several are not: a cell reached from
mutually exclusive arms has its latest write inside ONE arm. A drop there runs
on that path alone, leaving every other arm's value held and released nowhere.
The writes' innermost covering node, their lowest common ancestor, is the nearest
point after all of them that every storing path reaches. It lies inside the same
lambda the writes do, which the cell's own scope node need not. A `(var u nil)`
at a function's head has the `Lambda` for a scope node, whose releases the
lowerer runs in the ENCLOSING function. The shape that needs the covering node
is a dispatch storing from each arm, with nothing reading the cell afterward
([region-cell-arm-demise.lisp](../../../tests/impl/region-cell-arm-demise.lisp)).

The **hoist** takes the seed to the node of every enclosing branch arm and loop
that does not also enclose the BINDER, iterated outward. A read can sit in an
arm the writes never reach, and a covering node can sit inside a loop the cell
outlives. The lowerer emits a node's releases after it, so a branch node's land
after the merge and a loop node's after the loop. An arm or loop the binder is
bound INSIDE keeps the seed. The cell is per-path or per-iteration there, and so
is its drop, matching its per-iteration mint
(`cell_content_drop_postdominates_arm_stores`).

**The counted store is emitted BEFORE the slot store.** `StoreLocal` consumes
the value register, so a retain emitted after it no longer names the stored
value. The emitter brings the operand stack's top instead, which is the
displaced prior (`nil` on the first overwrite). The retain then pins nothing and
the stored value dies at its producer release. Same retain-while-on-top
discipline as `lower_call`'s borrowed-arg retain; pinned by
[region-reassign-callresult-store.lisp](../../../tests/impl/region-reassign-callresult-store.lisp).

**A value a 1-slot container holds is a runtime fact.** Which region the content
lives in is decided per store. So every mint of that content that is not
adjacent to the store, such as the `Return` handing the final value to the
caller, reads the region off the VALUE. The reason is mechanical. Each store
discharges its value's producer claim with a release that *unmaps* the
allocation's static slot (`take_runtime_region_for_drop_slot`), so past the last
store the slot names nothing. `cell_stored_regions` carries the class to the one
predicate that decides the encoding (`coalescible_solver_region`), beside the
module-scope dynamic classes it already refuses. Left coalescible, the mint
resolves an emptied slot and the equivalence oracle detonates. That is the loud
face of a mis-coalesce, and what that oracle is for
(`coalescible_refuses_a_cell_stored_value`,
[region-pair-heap-content-uaf.lisp](../../../tests/impl/region-pair-heap-content-uaf.lisp)).

**The gate.** The model is gated exactly where it claims a reference UNCOUNTED,
and nowhere else. The sole-held question ("no other *read* binding may hold the
region"; an ANF temp or a write-only statement wrapper is not an alias) is asked
of:

- **the module-scope cell's every region**. That cell ADOPTS the producer's
  reference for the init and every stored fresh allocation, so a second name
  would read a value the next overwrite frees. Its regions must also be **not
  returned**. A return transfers the same reference to the caller, whose
  value-based release consumes it, and two static owners of one reference is a
  double-free.
- **the fn-local cell's INIT** — the one value it takes uncounted. An aliased
  init withdraws the donation, not the model ("What the cell donates", below).

Its STORED values ask the narrower question the next section states.

**The store-site pin asks only that the store run once per binding of the name
it reads.** The pin moves a producer release EARLIER, back to the store that took
the value. Every `decref_point` pass is a maximum: each contributes a lower bound
and the latest wins ([the anchors](anchors.md)). So an alias of a stored value
refuses nothing. Its reads extend the region's release through the ordinary
binding chain, and the pin lands at or after the store AND at or after that
alias's last read. The counted store itself claims nothing from anyone. The
cell's reference is its own, taken by the incref-on-store and released by
drop-on-overwrite or the content drop.

What the pin cannot survive is **one producer reference against N pins**. A
name the store READS, bound outside a loop that re-runs the store, hands that one
reference to every iteration. A per-iteration release then frees a reference the
producer never took (`reassign_gate_refuses_a_feeder_bound_outside_the_loop`).
The read is what makes a name the store's source rather than a bystander of its
region. A phi version an `if` merge introduces, or an alias bound after the
loop, shares the region while holding no reference the pin can release twice
(`reassign_gate_counts_a_phi_carried_returned_value`,
`reassign_gate_counts_an_aliased_forwarding_link`).

A second cell that stores the value refuses nothing either, whether or not its
store runs. Each cell's store takes a reference of its own, so the producer's one
reference still faces one release. A search that keeps the last case in one cell
and the failing case in another has this shape
(`reassign_gate_counts_a_value_two_cells_store`,
[region-cell-two-stores-uaf.lisp](../../../tests/impl/region-cell-two-stores-uaf.lisp)).

The everyday name a store reads is a collection walk's element. `each` binds one
(`(let [p (get items idx)] …)`), so `(each p in (pairs t) (assign u p))` stores
through `p` where a hand-written `while` stores the read directly. Each binding
of `p` faces one store, so the pin is exact
(`reassign_gate_counts_a_feeder_as_no_holder`,
[region-cell-feeder.lisp](../../../tests/impl/region-cell-feeder.lisp)).

Refusing the idiom costs more than promptness. On the baseline the cell holds no
reference at all, so only its producer's reference protects each stored value.
The binding chain extends that release out to the cell's last use, hoisted past
any loop the cell is carried across. One release then serves a region minted per
iteration, so a loop that stores an element it named first strands every
iteration's value but the last, permanently. That is the conditional-accumulate
idiom, `(each x in xs (when (better? x best) (assign best x)))`. The scheduler's
unjoined-error scan is one. What each call stranded there was the fiber table
snapshot, the fiber inside it, and everything the fiber's closure reaches
(elle-lisp/elle#1186).

**What the cell donates it must hold alone; what it counts it need not.**
The sole-held question is asked on behalf of exactly one thing: the
**donation**. The init is the only value a fn-local cell takes uncounted. The
define stores it and the model suppresses its region's ordinary decref, so the
producer's one reference becomes the cell's. A second binding naming that value
is then left with no release of its own and a read that outlives the first
overwrite. Every *assign*, by contrast, takes a counted store, which claims
nothing from anyone: the region keeps its ordinary decref and the cell's
reference is its own.

A name the store consumes is no holder here either, and the donation asks one
fact more of it than the pin does: **nothing reads the name after the store**.
The donated reference has no release of its own, so a later use would read a
value the first overwrite has freed. The pin, being a maximum, would merely land
later. Such a name is the store's **feeder**, excluded from the donation's
holder index exactly as an ANF temp `(let [_t e] _t)` is. The temp is that same
value flow under a binding the ANF lift made. A reassigned
binding is never a feeder: it names a slot, not a value.

So an alias of the init is a reason to stop donating, not a reason to refuse the
model. Take another read binding that names the init value, as in
`(let [xs (list …) @r xs] …)`, a cursor walk's shape. There the cell **counts
its init too**: an `IncrefValueRegion` ahead of the binder's store, balanced by
the same drop-on-overwrite that balances every later store. The init region keeps
its ordinary decref, routed, as any release is, through the slot recorded for
it, which is the *allocating* binder's. Nothing is suppressed, so nothing is
claimed twice, and the alias's own read stays safe however late it sits.

That route is the allocating binder's slot, so the shape it serves is the one
whose init the **alias** allocated: `xs` above, whose slot no `assign` repoints.
An alias of a value the **cell's own** binder allocated has no such slot to
offer. The only recorded one is the cell's, which "a mutated slot is not a
release route" (below) refuses. Such an alias instead takes a reference of its
own wherever its init reads the container ([reads.md](reads.md)). That
withdraws it from the sole-held question and hands the donation back. It does so
even where only *some* path of the init reads the container,
`(let [k (if c r (list))] …)`. What still leaves the alias a holder is an init NO
path of which reads the container.

One overlap takes the counted-init route rather than the donation: an aliased
stored region that is ALSO among the binding's own source regions. The phi of a
conditional `assign` produces it by copying the store's regions onto the
binding. The suppression never reaches a stored region. So a donation granted
over the overlap would leave the binder's uncounted store with no reference for
drop-on-overwrite to release. Counting the init balances it, and an immediate
init makes that retain a no-op. The counted init still needs a binder to retain
at, which the chain's source supplies. A chain whose source is a parameter has no
such store, so it keeps donate-or-refuse. The reference is the test:
`reassign_gate_counts_an_aliased_init`,
`reassign_gate_counts_an_aliased_assign_value`,
`reassign_gate_counts_an_aliased_forwarding_link`, and
[region-cell-aliased-store.lisp](../../../tests/impl/region-cell-aliased-store.lisp) for the measured shape, with
[region-cell-aliased-store-uaf.lisp](../../../tests/impl/region-cell-aliased-store-uaf.lisp) pinning the alias's reads under guardfree.

**What a read of the container takes is [reads.md](reads.md).** A read borrows
a reference the next overwrite kills, so the reader takes a counted one of its
own. A loop parameter is such a container, and so is every version an `assign`
targets. Which reads count, and which binder forms emit the retain, are
that document's; the model its readers read from is this one's.

**A loop parameter's init source is not a second holder.** `sole_held` counts
distinct *bindings*, and functionalization gives a cell carried across a loop a
second binding for one source name. The `while` becomes a `Loop` whose parameter
is a fresh version of the binding, initialized from the pre-loop version
(`(loop [last#1 last#0] …)`), and every read after the loop resolves to the
parameter. Counting names, the init region reads as two-holder, and the gate
refuses any loop-carried cell whose init is a heap value. A `nil` init, carrying
no region at all, passes.

The count argument says the pair holds **one** reference, not two. A plain `Var`
read mints nothing, so the loop's init edge *forwards* the reference the pre-loop
version held rather than adding one, and that version is dead from the loop's
entry. Admitting the cell puts the init region in `suppressed_decref_regions`,
which is keyed by *region*, so it cancels both names' ordinary decrefs together.
That leaves exactly one release channel against exactly one reference:
drop-on-overwrite for a displaced init, the content drop for one never
displaced. So a holder that is the binding's own loop-init source does not count
as an alias of it.

The exclusion is that edge and nothing wider. A **genuine alias**, a *different*
source name bound to the same value as in `(var keep last)`, is no forwarding
edge. It keeps refusing the fold, which it must: the region-keyed suppression
would cancel that name's own decref while it still holds the value. It costs the
donation alone (above): the cell counts that init instead.

**A chain of forwarding edges hands one reference along, so the fold follows it
whole.** Two sequential loops over one binding give the name three versions,
`last#2 ← last#1 ← last#0`. Each `Loop` init is the bare `Var` read that mints
nothing, so the three still hold **one** reference between them. The fold
resolves every version to the chain's **last** one, and it resolves the *queried*
binding too. Each link asks the gate about the one folded name, which is what
lets a middle link take the model at all.

A middle link differs from `last#0` in the one way that matters: it carries a
1-slot cell of its own, so its content drop is a second channel for the reference
the chain forwards. The link that **receives** that reference already releases
it, at its first overwrite, where its slot still names the forwarded value, or at
its own content drop when nothing overwrites it. So a **forwarding** link emits
no content drop. It keeps the two other things a cell owes: drop-on-overwrite for
each prior it displaces, and the store-site pin.

The suppression is read over the chain rather than over one link. Every link
keeps its **own** assign-value regions' decrefs, one producer release per stored
value. A downstream link's source regions include every upstream link's, because
the `Loop` init copies them. So a link suppresses only what **no** link in the
chain keeps: the init region, and nothing else. Suppressing an upstream link's
value regions would leave each value it displaced with a store incref and no
producer release.

The same fact decides *where* those regions are released, against two routes
that would each drag one release past a loop that stores N values. A cell binding
names the slot rather than any one value, so no cell's stored value rides **any**
cell binding's uses. The downstream link's uses sit past the loop the upstream
link stores in. And an **uncounted opcode read** of a cell (`%get`/`%first`/
`%rest`) borrows out of whatever the cell holds now. The *cell's* reference is a
second protector of that borrow. Where the cell drops it at or after the borrow
dies, extending the producer's release to the reader buys nothing, so the stored
value keeps the store-site pin. Where the borrow flows on past the cell's own
last access, the producer's reference is its only protection and the extension
stands. An ANF producer temp is neither a cell binding nor a stored value and
still extends normally, which keeps the release after the allocation it names.
(An uncounted read in **tail** position keeps its own answer: the borrow leaves
the activation, so the return claims the cell's reference and the gate refuses.)

The chain is admitted or declined **whole**. A link the gate refuses stays at the
unsuppressed baseline, where each value's ordinary decref is the release of the
producer's reference. The next link's drop-on-overwrite would then release that
reference a second time. Declining every link together keeps the "one
reference, one channel" accounting true by construction. An alias of a link's
STORED value declines nothing: its reads extend the store-site pin, as outside a
chain. An alias of the fold's init moves the whole chain to the counted-init
route. The reference is the test:
`reassign_gate_keeps_loop_carried_cell_forwarded_from_a_cell`,
`reassign_gate_counts_an_aliased_forwarding_link`, and
[region-cell-forward-chain.lisp](../../../tests/impl/region-cell-forward-chain.lisp) for the measured shape.

Module scope never reaches this edge. A top-level reassigned mutable compiles to
a capture cell, and functionalization does not promote a capture cell to a loop
parameter. Its RC lives in the cell-update opcode ([cells.md](cells.md)).

Runtime-counted escapes do **not** refuse the gate, deliberately. Each of these
adds a *counted* reference with its own balanced release, apart from the cell's
claim:

- a store into another container (the push/put funnel increfs at runtime);
- a capture into a closure env (alloc-scan incref, cascade decref);
- an opaque-call arg clique (mutual may-store edges whose compile-time increfs
  the target's free-time cascade balances);
- value-succession into the binding's own next value
  (`(assign acc (pair i acc))`, alloc-scan counted).

Refusing them regresses the canonical accumulator and reassign pins straight
back to UAFs.

The check is per-binding, all-or-nothing: if any held region fails, the binding
falls back entirely. Failing the gate is never a correctness loss. The fallback
is the unsuppressed baseline, where every value region is released by its
ordinary decref at its binding-chain-extended `decref_point`. That over-keeps (a
displaced prior lives until the binding's last use) and never mis-frees, *with
one exception the returned-binding case introduces, below, and one the
fallback's own value route demands a backstop for, next.*

**The fallback's value route is not unconditionally safe — the mutated-slot
backstop.** For a call-result region with a known binding slot, "released by its
ordinary decref at its `decref_point`" is a `LoadLocal slot` +
`DecrefValueRegion` (`emit_decrefs_for`). That releases the *runtime* value in
the slot, not a static region id. For a TOP-LEVEL (file-letrec) reassigned
binding that route is poisoned. A `(deref-cell x)` read is solved to the cell's
INIT region, so the init region's `decref_point` is extended to that read's last
use, which a reassignment has pushed PAST the first overwrite. The emitted
`LoadLocal slot` then loads whatever the slot holds at the read (a later, live
value) and frees *it*. Two interleave-reassigned cells then read each other's
last value
([region-mutable-reassign-flow.lisp](../../../tests/impl/region-mutable-reassign-flow.lisp) facet 3;
[region-mutable-reassign-branch.lisp](../../../tests/impl/region-mutable-reassign-branch.lisp);
[region-toplevel-mutable-reassign.lisp](../../../tests/impl/region-toplevel-mutable-reassign.lisp)).
So `analyze_regions_with` records the init and assign-value regions of every
top-level reassigned binding in `RegionInfo::mutated_binding_value_regions`
UNCONDITIONALLY (before the gate). `emit_decrefs_for` SKIPS the value-routed
release for any region there.

One region is exempt from the skip: a value a counted module-scope cell stores
(`cell_stored_regions`). Its route is the producer's own ANF slot rather than the
cell's, and the cell's counted reference makes it safe to release there. Every
release that loads that slot takes the same route: a call's move, a branch arm's
compensation and a relocation's replica ([the region instructions](../../../src/lir/lower/regions.md)).
Every static optimization still refuses it on the set's account. On the gate-refused
baseline the skip is an over-keep until teardown, never a mis-free. Where a loop
stores, that over-keep is unbounded, which is the fallback's cost. When the gate
donates, the regions are already in `suppressed_decref_regions` and never reach
the route.

Fn-local reassigns are deliberately NOT recorded. Their final value's release
*is* a legitimate scope-exit slot route (no teardown root frees it). The
scope-based solver shares regions, so skipping there leaks an aliased value
([region-tailcall-arg-transfer.lisp](../../../tests/impl/region-tailcall-arg-transfer.lisp)).
Counted cell reads ([reads.md](reads.md)) keep a read from claiming the init
region, and the backstop is the correct-by-construction floor they build on.

**Returned fn-local reassigned mutables — the return claims the MINT's
reference, not the cell's.** Every `Return` mints one owning reference
(`lower_return`'s `IncrefValueRegion`), which the caller balances with a
`DecrefValueRegion` at the call result's `decref_point`. That mint is a
reference the callee did not have a moment earlier, so it takes nothing from
anyone. A fn-local cell's own reference is likewise its own, taken by the
counted store. Two references, two independent channels: the returned binding
takes the **same container model** an unreturned one takes, and being returned
decides nothing about it. Each channel is exactly one release. A scheduler park
is what makes a second one fatal rather than latent: a park rebuilds the value at
rc 1, so the extra decref frees it before the caller reads
([region-reassign-return-park-uaf.lisp](../../../tests/impl/region-reassign-return-park-uaf.lisp)).

The order is what makes the pair exact, and the lowerer supplies it. The mint is
emitted before the `Return` node's own releases (`lower_return`), and the cell's
demise is that node, because the tail read of the binding is the cell's last
access. So the sequence at the tail is mint, then content drop: the caller leaves
holding the reference the mint created and the cell's is gone. A loop-carried
cell's displaced priors take drop-on-overwrite as an unreturned cell's do, which
keeps the accounting per-value rather than per-binding. Without it every value
but the last is stranded, one region per trip
([region-loop-acc-return.lisp](../../../tests/impl/region-loop-acc-return.lisp)).

What the returned binding does still suppress is the binding's OWN regions
(`binding_regs \ kept`). When the binding is assigned ONCE, its binding region
and its assign-value region coalesce (`binding_regs == regions`), so there is
nothing to suppress. A **loop** over the cell breaks that coalescing. The binding
gets its own loop-carried region (the slot that carries the accumulator across
the back-edge), DISTINCT from the per-iteration assign-value region, yet both
name the same runtime value at the tail. Leaving both unsuppressed emits a
value-route decref for EACH at the `Return`. The second of those two releases of
one reference frees the caller's minted reference before the caller reads it
(the loop-reassigned-return double-free,
[region-capture-cell-string-accum-uaf.lisp](../../../tests/impl/region-capture-cell-string-accum-uaf.lisp),
under guardfree).

**A `Return` is a reader of the cell's content.** A stored value's producer
release is pinned to its store site because the cell's counted reference takes
over from there. So the cell protects anything that borrows the value afterward,
up to the point the cell drops it. The return borrows exactly that way: it hands
the content out and the mint pays for the caller's copy, so the producer's claim
owes the `Return` nothing. Left unheld, the ordinary returned-region extension
(`return_sites`, `decref::populate_decref_points`) drags the store-site pin back
out to the `Return`. One release there names whatever the producer's ANF slot
holds LAST, and every earlier value of a loop is stranded.

The hold-back is the predicate the uncounted-read extension already asks, against
the same `cell_drop_point`. It rests on the same fact: the cell's reference
protects a borrow only up to the point the cell drops it. Where the cell drops
the value at or after the `Return`, the extension buys nothing and is skipped.
Where it drops EARLIER, the producer's reference is the return's only protection
and the extension stands. That costs the store-site pin and leaves the
over-keep, the safe direction to be wrong in. The reference is the test:
`reassign_return_does_not_extend_a_cell_stored_value` for the hold-back, and
[region-loop-acc-return.lisp](../../../tests/impl/region-loop-acc-return.lisp) (under
guardfree) for the measured shape.

A returned binding whose init has a second holder counts its init, as an
unreturned one does. With no binder to count at, it stays at the baseline.

**Returns mint one owning reference (borrowed captured upvalues).** Every
`Return`, and the native-tail post-block in
[tail.rs](../../../src/lir/lower/control/call/tail.rs), mints the caller exactly
one owning reference ([the return mint](returnmint.md)). The caller balances it with
a `DecrefValueRegion` at the result binding's decref_point. That single
convention is what makes a returned **borrowed captured upvalue** safe. The
closure env owns such a value (the capture-incref, cascade-released when the
closure region dies), so this activation has no claim of its own to hand out.
The mint supplies the caller's reference *without* touching the env's. The
caller's `DecrefValueRegion` drains the mint, not the captured value's rc, so the
env keeps holding the upvalue and the next read is safe
([http.lisp](../../../lib/http.lisp)'s `require-compress`;
[region-captured-return-move-uaf.lisp](../../../tests/impl/region-captured-return-move-uaf.lisp)).
Symmetrically, a freshly-allocated callee result survives its own decref_point
because the mint is emitted *before* it.

The mint is unconditional, so an escaping-closure return and a same-activation
return take the same path. Minting one that could have moved costs a +1 the
caller's decref reclaims. Whether a closure escapes is the escape analysis's
answer (`EscapeInfo`, [escape.rs](../../../src/hir/escape.rs)). The consumers
that need it read it (`tail_callee_defers_release`, the reassign gate's return
facet), and the return-mint path never does. The tail-call-arg twin
(`tail_arg_is_borrowed`, [control.rs](../../../src/lir/lower/control.rs)) needs
no escape test either: the callee's owned-param release, which always fires,
balances its mint.

**How a captured binding realizes its cell is [cells.md](cells.md).** A captured
binding is the same 1-slot container this document describes, realized at
runtime. The capture cell's update increfs the new content and decrefs the
displaced prior unconditionally, so there is no fallback to suppress. That
document owns which realization a binding takes (a compiled `MakeCaptureCell` in
its own slot, or a `populate_env` env cell). It also owns what a read through one
borrows, and where the cell's own release lands. The model they realize is this
one's.

A read consumed within the same expression that overwrites the value is the
one tolerated edge of every mutable container, a cell included
([semantics](../../regions/semantics.md)).
