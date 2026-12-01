# The region IR

<!-- audited: 2026-12-01 -->

A design, not yet built: the region IR is LIR with release and move instructions and block parameters, and the verifier checks it.

The region IR is the code layer of [the specification](../spec.md).
[LIR](../impl/lir.md) is what this implementation lowers to today, and
[conformance](../impl/conformance.md) says how the one becomes the other.

## What it is

The region IR is LIR with release and move instructions, block parameters and
an out register added; the verifier refuses each count instruction and each
slot instruction, and the flip deletes them.

So one IR type holds the present lowering and the new one until the flip. The
present lowering emits what it emits today. The new lowering emits no count
instruction and no slot instruction, and the specification's region IR is the
part [the verifier](judgment.md) accepts.

The instruction set is LIR's, with the additions below. Each instruction kind
has one rule, in a match with no wildcard, and that rule states the facts the
instruction gives ([the facts](facts.md)).

## What it adds

| Addition | Meaning |
|----------|---------|
| Release | `release v` frees the region that holds the value `v`. A release names a value, never a region. |
| Param | `param i` writes the function's parameter `i` into a register. |
| Block parameters | A jump and a branch hand one argument to each parameter of the block they enter. An emit's resume block takes one parameter, the resume value. The region IR has no local slot. |
| Move | `move v into c` makes the container `c` the owner of `v`, and `move v` gives `v` to the fiber. No other instruction changes an owner ([moves](moves.md)). |
| Out register | A step that takes a value out of a container writes it into its `:out` register, so a Release names it as it names any other value. |

A value therefore has one definition. The Join, Recur and Break rules apply to
a jump as they are written ([the ownership rules](ownership.md)).

## What the verifier refuses

| Instructions | Why |
|--------------|-----|
| `IncrefRegion`, `DecrefRegion`, `IncrefValueRegion`, `DecrefValueRegion`, `DecrefCellRegion`, `DecrefPostponed`, `AdoptRegion`, `AdoptCellRegion`, `AdoptIntoActivation`, `FreeRegionGroup`, `AssertRegionMatches` | each belongs to the count protocol |
| `LoadLocal`, `StoreLocal` | each reads or writes a local slot |
| `Put`, `Del`, `IntrPush`, `IntrStringPush`, `IntrBytesPush` | each stores or allocates by a run-time tag |

The row of instructions that store or allocate by a run-time tag is a target
([the judgment](judgment.md)): the verifier refuses each as it refuses a count
instruction. The new lowering reaches those operations only through a call to
a native with a declared signature.
[Refused](refused.md) names the other kinds the verifier refuses, each a kind
that has no rule yet.

A call instruction also carries fields of the count protocol: `moves`,
`defer_callee_release`, `deferred_release_slots`, `borrowed_arg_slots`,
`late_mints` and `args_region`. The new lowering leaves each empty.

## Instances

The Sink rule and the Call to a parameter rule ([signatures](signature.md))
let a call site choose for a parameter, so one function runs as more than one
instance.

The lowering emits one body per function, in which each release and each
onward call that depends on a parameter is marked with that parameter. An
instance is that body stamped for one choice, built when a site that calls or
passes the function asks for it.

- A choice says which parameters are sunk, and which parameters borrow from
  each sunk one.
- A choice says whether the instance holds the release of the closure it
  runs, under the Closure called rule ([signatures](signature.md)).
- A choice for a function polymorphic in a parameter also names the signature
  of the function a call site passes there, and never the function
  ([signatures](signature.md)).
- A choice for a function that calls through an immutable binding names the
  function the binding holds, once the binding is known ([linked](linked.md)).
  Where the binding is a captured parameter, the choice names the signature
  that the maker's choice names.
- An instance may take an argument the function does not declare, which
  exists to be released.
- An instance holds plain releases and no mark. The verifier checks each
  instance as an ordinary function.
- A later unit stamps an instance from the body the callee's code object
  stores.

A closure value holds its captures, and an instance of its code for each
choice a call through it makes ([signatures](signature.md)). A call that names
its callee by its code, as a closure constant or a closure id
([the callees](callees.md)), names an instance of that code. A call through any
other value names the signature it reads and its choice, and runs the instance
the value holds for that choice ([the principles](principles.md)). The site
that passes a closure reads the calls of its receiver, so that site names the
instances the closure holds.

No rule says yet which instances a closure value of a function polymorphic in
a parameter holds, so such a value is refused, a target
([the judgment](judgment.md)).

## A data form

The verifier and leek are written in Elle and read the IR as data: one struct
per function of a unit, children included. A test of either is hand-built IR
in that form. [The data form](form.md) gives its layout.
