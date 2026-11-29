# Where a release is anchored

<!-- audited: 2026-11-29 -->

Where the solver anchors a release: what each binding form pins, and what a
`break` does to the releases its jump passes over.

## A binder's init release lands after the slot store

A binding's initializer is an ordinary expression, so `lower_expr` emits its
releases where it emits every node's: immediately after the node. That position
is **before** the binder has stored the value into its slot. A release landing
there does the wrong thing on either route ([two resolutions](mechanism.md)). A
**value-routed** one reloads the holder slot, reads the `nil` the binder
pre-stamped and releases nothing. A **slot-resolved** one names the region
directly and frees a value the binder is about to store, leaving the slot
pointing into freed pages.

A release lands there only when the initializer is *itself* the region's
`decref_point`. That is the unused-binding narrowing: nothing reads the bound
name, so the value's last use is pulled back to where the value was made. `Let`
and `Letrec` therefore route the init node through `deferred_decref_points` and
emit its releases themselves, after the store
([region-unused-let-binding.lisp](../../../tests/impl/region-unused-let-binding.lisp) is the pin).

`Define` is the binder that must not be narrowed there at all, because **a
`def` evaluates to what it bound**. Every other binding form's value is its
*body*, so an init no name reads is dead at the init. A `def`'s value IS the
init, so it is live wherever the `def` is: handed to a callee, returned, bound
to a second name, or propagated out of a `begin` or a branch arm. The
narrowing's floor for a `Define` is therefore the point the walk gave the `def`
itself (`propagated_inits`, [lastuse.rs](../../../src/hir/liveness/lastuse.rs)).
That is the enclosing consumer when there is one. When the `def`'s value is
discarded, it is the `Define` node, whose releases `lower_expr` emits after
`lower_define` has stored. Narrowing below that frees the value under the
expression it was handed to
([region-define-init-release-uaf.lisp](../../../tests/impl/region-define-init-release-uaf.lisp)).
Leaving it at the init frees nothing
([region-define-init-release.lisp](../../../tests/impl/region-define-init-release.lisp)).

So a `def`'s initializer region is released by the ordinary last-use mechanism,
whatever it holds. A cell-free self-recursive `def` relies on this. Its closure
region needs no suppression, because the binding's last use as a **callee**
resolves to the node that consumes it. The release then lands where the
recursion has already completed ([selfrec.md](../selfrec.md)).

## Every binder records its scope

A `Var` read inside a `While`/`Loop` is extended to the loop node when the
binding it names is bound **outside** that loop
([lastuse.rs](../../../src/hir/liveness/lastuse.rs)). The body re-reads it on
every iteration, so its region has to outlive the loop. The premise is a
containment test: is the binding's **scope node** a descendant of the loop? It
is only as good as the scope map is complete. A binder the walk does not record
has no scope node at all, and an absent scope is read as *bound outside*.

Both wrong answers cost something, in opposite directions. Read as bound
**inside** when it is not, the release fires per iteration and the next
iteration reads a freed region, a use-after-free. Read as bound **outside** when
it is not, the release is hoisted past a loop whose body re-allocates the value
every iteration. One release then covers N allocations, and N−1 regions are held
to fiber teardown, an unbounded leak. Neither direction is a safe default, so
the answer must come from a recorded fact rather than from absence.

So every binding form records its scope: `Define`, `Let`, `Letrec`, `Loop`,
`Destructure`, and a `Match` arm's **pattern**. The pattern's names carry a
region they did not allocate. A projection out of the scrutinee is an uncounted
read ([rules.md](rules.md) Rule 4's borrowing node), so it resolves to the
*scrutinee's* region. The binding-chain extension then carries the scrutinee's
release out to wherever the projection is last used. Unrecorded, an arm that
reads a name its pattern bound hoists the whole scrutinee's release past the
enclosing loop. Every object the scrutinee holds strands once per iteration. It
strands on the arm that runs and equally on one that never does, because the
extension is structural.

A `Match` pattern records only its scope, not the init registration
`Destructure` also makes, and the difference is where the bound names are
readable. A `Destructure`'s names are read by *later siblings*, so the
destructured value's own last use must be extended to cover them. A `Match`
arm's names are readable strictly inside the `Match` node's subtree. The
scrutinee's last use is the `Match` node itself, because the branch consumes it,
and that already post-dates every read of a projection in any arm. Registering
an init would also expose the scrutinee to the unused-binding narrowing.
`compute_last_use`'s first phase pulls an init's last use back to the init
itself when no bound name is read. That would shrink a lifetime the `Match` node
already states correctly.

Pinned by [region-match-bind-loop.lisp](../../../tests/impl/region-match-bind-loop.lisp),
the reclamation, with the arm-taken, arm-not-taken, nested-loop and guard faces
driven as rows. The `struct-match` probe in
[the branch probes](../../../tests/impl/probe/branch.lisp) gives the per-op
rate. [region-match-bind-loop-uaf.lisp](../../../tests/impl/region-match-bind-loop-uaf.lisp)
is the soundness complement. A pattern-bound projection stored, returned, broken
out of the loop, captured, or carried across a yield must survive the
per-iteration release.

## A rest pattern's collection is built, not read out

Every other name a pattern binds is a projection of the scrutinee, and a
projection is an uncounted read ([rules.md](rules.md) Rule 4's borrowing node).
It hands back a value living inside the scrutinee's own pages, so it owes no
release of its own. A **rest** name is the one that is not a projection.
`[a b & r]` lowers to `ArraySliceFrom` or `ArrayMutSliceFrom`, by the
scrutinee's mutability, and `{:k v & r}` lowers to `StructRest`. Each BUILDS a
fresh collection in a region the opcode mints for it. That is a new
array of the elements past the fixed ones, or a new struct of the keys the
pattern did not name. Read as a borrow, that region has nobody to release it:
one region per destructure, whether or not the rest name is ever read, at a rate
flat in the scrutinee's length.

So a rest name holds an **owned** value, and the solver gives it what it gives a
lambda's owned parameter: a placeholder region in `call_result_regions`, and no
`alloc_here`. The region is phantom on purpose. The opcode mints the physical
region at runtime, so there is no compiled allocation for a static slot to name,
and a slot-resolved release would name nothing. The lowerer parks the built
collection in a stack slot of its own and records that slot as the region's
route. A decision tree binds one rest name at several leaves, and every leaf
parks into that one slot. The ordinary value route does the rest: `LoadLocal`,
`DecrefValueRegion`, nil-stamp, at the placeholder's `decref_point`.

The slot is the lowerer's rather than the rest name's, because the rest name is
an ordinary binding and may be captured. A captured binding lives in the env,
where a release leaves no nil-stamp and the abandoned-frame walk can read no
receipt ([unwind.md](unwind.md)). A stack slot of the lowerer's own gives every
rest collection one stamped, walkable route whatever its name goes on to do.

No name in the program loads the parked slot, and the tail-call exemption has
to be told about such a route. The exemption reads a region's release route as
a slot and compares it against the slots the call passes
([relocate.md](relocate.md)).

Two pins decide where the release lands, and both are the general machinery
rather than anything this shape adds:

- **The binding chain**, which carries the release over each holder's uses
  exactly as it does for any other binding. A rest name read after the
  destructure, stored, captured, or returned keeps its collection as long as
  any other owned value does. The escape that funds each of those is counted at
  its own site.
- **The destructure node**, as the base. A rest name nothing reads has no uses
  for the chain to extend over, and a region with no pin at all gets no release
  emitted. That strands the shape that provokes it most,
  `(let [[x y & r] a] x)`. Each placeholder is therefore pinned to the
  `Destructure` or `Match` node whose pattern binds it, the same base a
  pre-allocated capture cell takes from its `Begin`. Every pin is a max, so a
  read still moves the release later.

For a `Match` that base also decides the paths a failed arm leaves behind. The
node is post-ordered after every arm body, so the base pin wins unless the rest
name's value escapes the match. The lowerer emits a node's releases after it,
past the merge that every arm, failed guard and rejected alternative arrives at.
A collection built by an arm that then failed its guard is released there, on
the path that abandoned it.

The placeholder is keyed on the rest sub-pattern **by position**, not on a
name. `HirPattern::building_rests` enumerates a pattern's builds in the order
`lower_destructure` reaches them. So an index into that list names the same
allocation on both sides: the solver mints the n-th placeholder for the n-th
build, and the lowerer parks the n-th collection against it. A name is what the
release is then carried OVER, and never what the region is found by. That is
what gives a build no name reaches a route like any other.

Pinned by [region-rest-pattern-slice.lisp](../../../tests/impl/region-rest-pattern-slice.lisp),
the reclamation, whose flat pattern and list rest are the discriminators that
must already read zero. `region::infer::tests::patterns` pins the placement,
structurally. [region-rest-pattern-slice-uaf.lisp](../../../tests/impl/region-rest-pattern-slice-uaf.lisp)
is the soundness complement. A rest collection returned, stored, captured,
carried across a yield, or read after the loop iteration that built it must
survive the release.

### What the names reach, and where the descent stops

The position keys the region; the **holders** decide where its release lands.
`HirPattern::rest_collection_holders` gives a sub-pattern the names that reach
its collection, and the binding chain carries the release over each of their
uses. A rest matched by a further pattern, `[a & [p q]]`, builds a collection
no single name holds. `p` and `q` are projections of that collection rather
than of the scrutinee, so it has to outlive both.

The descent stops at a nested rest that builds a collection of its own.
`[a & [p & q]]` builds two, and `q` holds the inner one. That collection is a
fresh array of values copied out of the outer one, so it points into no page
the outer collection owns and owes it nothing.

So a sub-pattern that binds no name has an empty holder set, and nothing
extends its release past the base pin. `[a & [& q]]` is the shape that reaches
it: the outer collection's only name holds the inner one. The destructure node
is late enough for it, because the inner build reads the outer collection while
the pattern is still being lowered and every name the pattern binds projects a
collection of its own. No operand of a tail call can name such a collection
either. So it takes none of the exemption below, and its release is carried
ahead of the call like the scrutinee's ([relocate.md](relocate.md)).

A decision tree folds a nested array rest into its parent, so `match` reads
`[x & [p q]]` as `[x p q]` and builds nothing. It keeps the baseline for a
nested struct rest whole (elle-lisp/elle#1127). It loads each name by walking
its own access path and re-runs the `StructRest` step on every path through
the rest, so the count there is a fact about the tree rather than the pattern.

One more shape keeps the baseline, for a reason of the relocation's rather than
the pattern's. A holder may be an operand of the body's frame-replacing tail
call. There the collection's release keeps its exemption and strands on the
closure path, because the caller holds no counted reference on an element to
move ([relocate.md](relocate.md)). The destructure keeps its release on every
other path, so `(let [[x & [p q]] a] (f p q))` is the one nested shape that
keeps the baseline rate.

### A wildcard rest builds nothing

`[a & _]` is how a destructure says "ignore the rest". The sub-pattern binds no
name and reads nothing out of the collection, so the collection is garbage from
birth. `lower_destructure` emits no build for it at all, which takes the rate
to zero rather than to one built and freed.

An array slice signals a type error on a non-array, though, and that check is
the pattern's whether or not anything reads what the opcode built. A fixed
element's own strict extraction makes the identical check, so `[a & _]` skips
the build while `[& _]` — which has no fixed element — keeps it and takes an
ordinary placeholder. `StructRest` signals nothing on any input, so `{:k v & _}`
and `{& _}` both skip.

One predicate answers this for both sides (`HirPattern::own_rest_builds`). A
build the lowerer skips and a placeholder the solver mints have to be the same
count in the same order, or every later index names the wrong allocation. Every
lowering of a rest reads it: `lower_destructure`, and the sequential `match`
fallback a suspending guard forces. So `[a & _]` builds nothing wherever it is
written.

The language-level half is
[destructuring-rest-wildcard.lisp](../../../tests/lang/destructuring-rest-wildcard.lisp): the
fixed names a `& _` pattern still binds, and the type error the skipped opcode
must not take with it.

The reclamation pins are the `q`–`y` rows of
[region-rest-pattern-slice.lisp](../../../tests/impl/region-rest-pattern-slice.lisp)
and the `match` rows of [region-rest-match.lisp](../../../tests/impl/region-rest-match.lisp).
Their `u` and `z` rows are the two baselines, each of which must read the FULL
rate. `region::infer::tests::patterns` pins what the solver records against the
node, and `hir::pattern::rest_tests` the three predicates both sides read.
`lir::lower::tests::release::restpattern` pins the parked slot and the
tail-call placement, per slot. Rows 13 to 15 of
[region-rest-pattern-slice-uaf.lisp](../../../tests/impl/region-rest-pattern-slice-uaf.lisp)
are the soundness complement. A name the inner pattern binds, read after the
destructure and handed to a tail call, must survive the release.

## `break` transfers its value; it does not consume it

A `Return` hands a value across a *function* frontier. A `break` is the
intra-function dual: it hands a value to the enclosing `block`, whose value is
its fall-through value **or** the value of any `break` targeting it. While the
block is *interior* to the function, no reference changes hands, because the
value stays in the same activation, so there is no mint. When the block is the
function's **tail**, the break's value is also the function's result and takes
the ordinary return mint (below). What a `break` does change is *where the
value dies*. Two facts compound, and the ordinary consuming-node treatment
(Rule 4) covers neither:

- `break` lowers to a store into the block's result slot plus a **jump to the
  block's exit label**. Control leaves the body there, so a release the lowerer
  placed at a `decref_point` inside the body is emitted into the break's
  unreachable fall-through and never executes at all. Treating `Break` as a
  consumer of its operand anchors exactly there, and the value is then held to
  fiber teardown, one region per break.
- The block's own exit label is not late enough either. The block's value may
  flow straight into a consumer (`(f (block … (break v) …))`), and releasing at
  the exit frees it under that consumer.

So the transfer is stated as two facts, both over structures the solver already
holds:

- **Region flow** ([walk.rs](../../../src/hir/region/infer/walk.rs), the
  `Block`/`Break` arms): a `Block`'s result region set is the union of its
  fall-through value's regions and every targeting `break`'s value regions. A
  binding that names the block's value therefore names those regions. The
  ordinary binding-chain `decref_point` extension carries the release past the
  binding's own last use. That keeps `(let [r (block … (break v) …)] (use r))`
  from freeing `v` under `use`.
- **The break pin** ([decref.rs](../../../src/hir/region/infer/analyze/decref.rs),
  the dual of `return_sites`): each broken region's `decref_point` is extended
  to `last_use[block]`. That is the node that consumes the block's value, or
  the `Block` itself when nothing does. The lowerer emits a node's decrefs
  *after* it, and for the `Block` that is after the exit label. So the one
  release fires on the break path and the fall-through path alike. Every
  `decref_point` rule is a max, so a later binding-chain or return extension
  still wins. A region a loop in the block makes takes a second release
  ([breakloop](breakloop.md)).

The lowerer needs no new instruction and no compensating release at the break
site. On a path that did not run the break, the value route reloads a slot that
still holds `nil` and the release no-ops. The branch-union release relies on
the same nil-stamp discipline.

Pinned here: [region-break-transfer.lisp](../../../tests/impl/region-break-transfer.lisp)
is the reclamation, the `break-value*` probes in
[the branch probes](../../../tests/impl/probe/branch.lisp) the rates, and
`region::infer::tests::blocks` the placement, structurally.
[region-break-transfer-uaf.lisp](../../../tests/impl/region-break-transfer-uaf.lisp)
is the soundness complement: a value broken out and read afterwards, stored, or
returned must survive.

### A break out of a TAIL block carries the return mint

The pin above places the release at the block's exit label. When the block is
the function's **tail**, that exit label is the last thing before the frame is
handed back. So the value the break carried is the *returned* value, and it
must leave with one owning reference. The release at the exit consumes the
callee's reference, and the caller's own `DecrefValueRegion` consumes another.
Only the return mint balances that, the same mint any other returned value
gets.

Both passes that decide "tail position" must therefore agree that a `break`
targeting a tail block is in it. `mark_tail_calls`
([tailcall.rs](../../../src/hir/tailcall.rs)) and `wrap_tail_returns`
([return_incref.rs](../../../src/hir/return_incref.rs)) each thread a
`tail_blocks` set. A `Block` in tail position adds its own id. A `Break` whose
target is in that set walks its value as a tail value. It marks a call there
`is_tail`, whose callee-side retain propagates, and wraps anything else in
`Return`, which mints.

The two flags answer different questions, and only a **function boundary**
invalidates the second. `in_tail` is severed by any node whose child is not its
result. `tail_blocks` survives every node except a `Lambda`, because a `break`
reaches its target's exit label by a *jump* and no enclosing construct can
intercept it. The shape that turns on the difference is the pervasive
`(fn … (forever … (break v)))`. The loop between the tail block and the break
is not itself a tail position, because the loop's fall-through value is the
loop's, not the function's. Yet `v` is the function's result. Sever the set
there and `v` is returned with no mint while the exit-label release still
fires, and the caller reads a freed value. `return_incref::tests` pins it
structurally: the mint count per break, with the interior-block control.
The tail-loop witnesses of
[region-break-transfer-uaf.lisp](../../../tests/impl/region-break-transfer-uaf.lisp)
pin it behaviorally. Their faulting shape is
[tls.lisp](../../../lib/tls.lisp)'s `tls/read`.

### A release the break jumps over is not a release

The transfer covers the value the break *carries*. Every **other** region whose
release sits in the same window is jumped over by the identical edge: inside
the block's body, at or after the break site, before the exit label. For a
region the break does not carry there is no consumer to hand it to. The release
is emitted into unreachable code and the region is held to fiber teardown.
`(block (let [x (mk)] (when c (break 1)) (use x)))` strands `x` on every
execution that breaks.

The close is the same pin, not a release at the break site. A per-path release
at the break would need a site-list of what to free there *and* a count argument
for each entry. The placement argument alone suffices, because a release moved
**later** can only over-keep. So a region whose `decref_point` falls in the
skipped window is re-anchored to `last_use[block]`. That is the first point
both the break path and the fall-through path reach, and the same anchor the
broken value takes. Carried and skipped regions then leave the block through
one release each, and the lowerer still needs no new instruction and no new
site-list.

"Skipped" is read off the structural order (`compute_order`, the same index
every `decref_point` comparison uses). A break passes over a node's releases
exactly when the node's post-order index is **at or above** the break's. That
covers the break node itself, whose own decrefs land in the dead block after
the jump. It covers every enclosing `let`/`begin` too, whose releases the
lowerer emits after the body.

Three boundaries bound the window. Two are about *how many times* a release runs
rather than where:

- **An iterative scope nested in the block** (`While`/`Loop`), for a region the
  loop body ALLOCATES. Such a value is re-allocated per iteration, so its
  release must stay per-iteration. Hoisting it to the block's exit would leave
  one release for N allocations. That is a worse leak than the one being
  closed, and the same re-allocation argument the `capture_loop_ext` "bound
  outside" guard makes. What the refusal leaves unserved is the iteration that
  BREAKS, whose value no successor displaces and no later release reaches. The
  break site answers that one rather than the anchor: the break opens a
  relocation point of its own, and the release is replicated there ([the
  break's point](breakpoint.md)).

  A region the loop merely READS is a different case, and the barrier is read
  off the allocation site rather than the release's position for exactly that
  reason. A parameter, or anything bound before the loop, is allocated once per
  activation. Its release only *sits* in the loop because that is where its last
  use is. One release at the anchor covers it exactly once, which is the count
  the re-allocation argument asks for. Refusing there strands a parameter on
  every call that breaks: `dt-lookup`'s `name` and `value`, compared against
  each dynamic-table entry in a `while` and then broken past.

  A region with no allocation site in the unit at all is a parameter by
  construction: the caller allocated it, so no loop here re-allocates it.
- **A `Lambda` nested in the block.** Its body's releases run in a different
  activation, against a different frame's slots. The enclosing block's exit
  label is not a point that activation ever reaches.

The third guards the anchor itself. The hoist's premise is that the exit label
is a point every path **reaches**:

- **A frame-replacing exit on the block's fall-through**: a `Call` in tail
  position, lowered as `TailCall`. That path leaves through the callee instead
  of arriving at the exit label. A release moved to the anchor would be dead on
  exactly the path that used to run it, one leak traded for another. Such a
  block declines the window whole.

  An exit inside a targeting break's own **value** is not that case. Reading it
  as one costs a region per call on any block with more than one break. On the
  break path the release is already jumped over, so there is nothing left for
  the exit to strand. The trade is one-sided: every other path gains its
  release, and that path stays exactly as it was. The shape is ordinary. A
  break's value is walked as a tail value in a tail block, so a `{…}` or `[…]`
  literal carried by any break past the first is a tail-marked `Call` sitting
  in the window. `dt-lookup` in [hpack.lisp](../../../lib/http2/hpack.lisp) is
  four of them.

  A `Return` node is **not** one of these, and reading it as one costs a region
  per call on the most ordinary shape there is. `Return` is what
  `wrap_tail_returns` puts around a *tail value*, and it is its only producer.
  `lower_return` emits the return **mint** and nothing else, so control falls
  through it. A `Return` can appear in a block's window in two places: the
  block's own tail value, and the value of a `break` targeting a tail block.
  Both reach the exit label like any other path. Declining there refuses the
  window of every function whose body is a `block` with a `break` in it, which
  is how a lookup helper is written.
  `(defn f [k] (block (let [x (mk k)] (when (hit x) (break …)) …)))` would
  strand `x` on every call that breaks.

  The tail-block idiom `(fn … (forever … (break v)))` is unaffected either way.
  The broken value's own pin applies: it is the *returned* value, and the return
  mint funds its release. The `forever` is an iterative-scope barrier that keeps
  the window off the loop body regardless.

All three leave the conservative baseline (the release stays where it is,
skipped on the break path), never a mis-free.

Pinned by [region-break-skip.lisp](../../../tests/impl/region-break-skip.lisp),
the reclamation, with all three boundaries driven as rows that must stay
bounded on their own releases. `region::infer::tests::blocks` pins the placement
and the boundaries, structurally.
[region-break-skip-uaf.lisp](../../../tests/impl/region-break-skip-uaf.lisp) is
the soundness complement: a value in the window that is read, stored, or
returned after the block must survive the moved release.
