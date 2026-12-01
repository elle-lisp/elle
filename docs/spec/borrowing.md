# Borrowing containers, in Datalog

<!-- audited: 2026-11-30 -->

How a container that holds only borrows takes its class, as Datalog that runs on proof.

[The ownership rules](ownership.md) state the Borrowing container rule in
words, [view](view.md) keeps the class where a rule reads it, and
[owning](owning.md) carries the class across a call. [Datalog](datalog.md)
holds the Store inside a unit rule, whose refusals choose the class, and
[liveness](liveness.md) the wait a borrow adds.

| Fact | Holds when |
|------|------------|
| `built(c, p)` | step `p` builds the container `c` from its operands alone |

| Derived | Holds when |
|---------|------------|
| `borrowing(c)` | the container `c` holds only borrows |
| `borrow(x, c, p)` | step `p` makes the borrowing container `c` borrow the value `x` |

## The rules

| Rule | Datalog |
|------|---------|
| Borrowing container | `borrowing(c) :- refused(v, c, p), built(c, a).` where `refused` is the Store inside a unit rule's, in the round before |
| Borrowing container | `borrowing(x) :- pass(y, x, p), borrowing(y).` |
| Borrowing container | `borrowing(r) :- call(r, f, p), arg(y, i, p), itself(f, i), borrowing(y).` |
| Borrowing container | `borrow(x, c, p) :- store(x, c, p), borrowing(c).` |
| Borrowing container | `read(v, c, p) :- remove(v, c, p), borrowing(c).` |

A container's class is fixed where it is made ([the memory model](memory.md)),
so only a container that a step builds from its operands takes one here. Such
a step is a MakeArrayMut, a Thaw, a mutable slice or a cell
([the facts](facts.md)). A call's result may hold values its callee made, and
the Mutable capture rule governs a closure, so neither is built.

A built container is borrowing where a store into it would be refused. Each
store into it then borrows the value, whose owner waits for the container, and
each removal from it reads, so nothing taken out of it is released. A store
includes the one the Allocation operand rule derives for an operand. Every
other rule reads neither a store into a borrowing container, nor a removal
from one, nor an operand of one. A value the fiber owns keeps its own release
when a borrowing container borrows it, so the container never owns a value.

A removal from a borrowing container reads, so the value it gives may make a
store into another built container refused. The class is therefore chosen in
rounds. Each round runs the ownership rules with the classes of the round
before, and makes borrowing each built container that a store into it
refuses. A round that adds none is the last, and every other round adds a
built container, so the rounds stop.

A block parameter handed a borrowing container is one, and so is the result
of a call that returns that container itself ([itself](itself.md)).

A crossing needs no clause. [Crossing](crossing.md) refuses a value that
borrows from a value that stays, and a borrowing container that borrows
nothing crosses as any other value does.

In `wt`, `x` is read out of `m`, so its store into `a` is refused in the first
round, and `a` is borrowing. `a` then borrows `x`, so `m` waits for the use of
`a` at step 5. In `mx`, `a` also borrows `y`, which the fiber made, so `y` is
released with `a`, after step 5.

In `rr`, `a` is borrowing, so the pop at step 4 reads `r` out of it. The store
of `r` into `b` is then refused, so `b` is borrowing in the next round, and
`a` waits for `b`.

In `fa`, `f` of [datalog](datalog.md) stores into `acc`, a parameter that no
step builds, so the store stays refused. In `n`, `x` is borrowed from `coll`.
Its store into `a` through `keep` makes `a` borrowing, and its store into
`journal` through `note` stays refused, since no step builds `journal`.

## Not written yet

- A native's declaration that its fresh mutable result holds only what it
  stores from its parameters, so that a call to `%thaw` or `@array` builds a
  container as a Thaw does.
