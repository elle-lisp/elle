# Moves in the region IR

<!-- audited: 2026-11-30 -->

A design, not yet built: a Move is the one instruction of the region IR that changes the owner of a value.

[The region IR](ir.md) holds the instruction, and [the data form](form.md)
gives its fields. [The ownership rules](ownership.md) decide which programs
the language accepts, from the core forms. The IR states each change of owner
that the lowering makes, so [leek](../../src/leek/overview.md) runs it and
[the verifier](judgment.md) checks it, and neither infers it.

## The instruction

| Form | Meaning |
|------|---------|
| `move v into c` | from this step on, the region of the container `c` owns the region of `v` |
| `move v` | from this step on, the fiber owns the region of `v` |

A step that makes a value gives the new value to the fiber, as the Unheld
value rule says. No other step changes an owner. A Move names a value by its
register, as a Release does. A Move of an immediate moves nothing, as a
Release of one frees nothing, so the lowering need not know whether a value
lives in a region. A Move to the fiber of a value the fiber owns changes
nothing.

## What the other steps leave to a Move

| Step | What it does to an owner |
|------|--------------------------|
| List, MakeArrayMut, MakeClosure, MakeCaptureCell | holds a pointer to each operand or capture, and owns none of them |
| A call that makes a fresh result | the result holds a pointer to each argument its signature stores into `:result`, and owns none of them |
| StoreCaptureCell, and a call whose signature stores a parameter into another | writes a pointer into the container, and moves nothing |
| Pop, and a StoreCaptureCell over a value | takes the pointer out of the container, and moves nothing |
| A jump to a block parameter | names the value anew, under the Recur rule, and changes no owner |

A container that holds a value it does not own borrows the value, and the
value's owner waits for the container's last use. That one statement covers
the Immutable capture rule, a mutable capture that is not late, and an
immutable value's operand under the Allocation operand rule.

So the lowering writes a Move for each store that the ownership rules derive:

- a Move into the new value for each operand that the Allocation operand rule
  stores;
- a Move into the closure for each capture that the Mutable capture rule
  stores, which is each capture that `late` derives ([captures](capture.md));
- a Move into the container after each call that stores a parameter into
  another, and into the result after each call that stores one into its fresh
  result ([calls](call.md));
- a Move to the fiber of each value that a removal takes out, under the
  Removal rule;
- the Moves of a crossing, as the section on a fiber below says.

A callee writes no Move of its own parameter. A parameter's owner is outside
the function, so its caller writes the Move that the callee's signature asks
for. A step that takes out a value no register receives, such as an
overwrite, leaves the value with its old owner. The lowering reads such a value
into a register first, and then moves it.

## Where a Move stands

A Move stands at any point after the step that makes its value and the step
that makes its container. Until the Move, the container borrows the value. A
value moved on one path into a join and not on another is in two states after
the join, which the Join rule refuses.

A Move uses its value and its container ([the points](points.md)). So the
fiber keeps its hold on the value until the Move, and a release placed before
the Move is a use after the free.

## Across a fiber

The fiber of a Move is the fiber that runs it. Under the Fiber value rule
([the ownership rules](ownership.md)), a Move into a fiber value gives its
value to that fiber, so no crossing needs an instruction of its own.

| Step | The Move the lowering writes |
|------|------------------------------|
| A resume that passes `v` to the fiber value `f` | `move v into f`, before the call |
| An emit, and the return of a fiber's body | none, because the fiber value owns what its fiber owns |
| A read that takes the payload `r` out of `f` | `move r`, after the read |
| A `fiber/new` of a closure `k` that the fiber owns | `move k into f`, after the call, as for any parameter stored into a fresh result |

The Move of a resume stands before the call, because the child may release
the value while the call runs. A `move r` of the payload that `f` holds takes
the payload out of `f`, so the fourth refusal below does not reach it. A read
that borrows the payload has no Move ([payload](payload.md)).

## What is refused

| Move | Why |
|------|-----|
| `move v into c` where the fiber does not own `v` | only the owner can move a value |
| `move v into c` where `c` is an immediate | an immediate holds nothing |
| `move v into c` where the region of `v` owns the region of `c`, or `v` is `c` | the chain of owners would close a cycle |
| `move v` where `v` is still in the container that owns it | the container would hold a value it neither owns nor borrows |

A container that holds a pointer to itself, or to a value its own region
already owns, needs no Move. The Store inside a unit rule accepts it as it
stands.

## The facts

| Form | Facts |
|------|-------|
| `move v into c` | `store(v, c, p)`, `use(v, p)`, `use(c, p)` |
| `move v` | `take(v, p)` and `use(v, p)`: step `p` gives `v` to the fiber |

The facts of an allocation, a store and a removal state the pointer that step
writes. Each gives a `hold`, a `read` or a `remove` fact, and none gives a
`store`. So in the facts of the IR, `store` comes from a Move alone.

## Not written yet

- The Datalog form of `take` and `hold`, and the rules of
  [datalog](datalog.md) and [removal](removal.md) over them for the facts of
  the IR.
- The Move rule in `facts-of` ([facts](facts.md)), and the new facts of each
  allocation, store and removal there.
- A Move into a free name that a callee stores into ([free](free.md)).
- The facts of a Move into a fiber value, beside the `cross` that its call
  gives ([crossing](crossing.md)).
