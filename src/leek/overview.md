# Leek

<!-- audited: 2026-11-29 -->

Leek runs a unit of the region IR on regions it holds as data, and reports each step where the run breaks a memory invariant.

[The judgment](../../docs/spec/judgment.md) states leek's two invariants and
why leek is the exact judge. [The data form](../../docs/spec/form.md) gives the
unit leek reads, and [the points](../../docs/spec/points.md) numbers its steps.
Leek is written in Elle, as a module whose function answers `{:leek leek}`. It
shares no code with the compiler. `elle leek` waits for a lowering that emits
[the region IR](../../docs/spec/ir.md).

| File | What it holds |
|------|---------------|
| [leek.lisp](leek.lisp) | `leek`: the frame, the run from block to block, and the answer |
| [heap.lisp](heap.lisp) | The regions: making, owning, freeing, and what a value reaches |
| [kinds.lisp](kinds.lisp) | The rule of each kind leek runs |

## What it answers

`(leek unit & args)` runs the entry function of `unit`, its first function, on
`args`. Each argument is an immediate. Leek answers a struct:

| Key | Value |
|-----|-------|
| `:result` | the value the entry function returns |
| `:verdicts` | each verdict, in the order the run met them |

A verdict is a struct. Its `:at` is the point where leek met it, and its
`:region` the region it names. A point is `[f p]`: `f` is the function's `:id`,
and `p` the step's point in view order.

| `:verdict` | Where leek gives it | Its other keys |
|------------|---------------------|----------------|
| `:stale` | a step reads a register whose value reaches a freed region | `:reg`, the register; `:freed`, the point of the free |
| `:twice` | a free reaches a region that is already freed | `:freed`, the point of the first free |
| `:unreached` | a region that nothing reaches is not freed | `:made`, the point of the step that made the region |

A unit that holds a kind with no rule below stops leek with the error
`{:error :leek :reason :no-rule :kind kind :at point}`. So does a step that
applies its kind to a value the kind does not take, with the reason
`:bad-operand`. Neither is a verdict, because the run has no meaning past it.

## The model

Each step that allocates makes one region, and that region holds the one value
the step makes. A pointer is `[:heap n]`, where `n` numbers the regions in the
order the run makes them. No immediate is an array, so no pointer reads as an
immediate.

Each region has an owner: the fiber, or the region of a container
([the memory model](../../docs/spec/memory.md)). A step that makes a container
over an operand whose region the fiber owns makes the container's region that
region's owner. That is the Store rule for a mutable container, and the
Allocation operand rule for an immutable one
([the ownership rules](../../docs/spec/ownership.md)). The region of any other
operand keeps its owner, and the container holds a pointer to it.

A free frees the region it names, and every region whose chain of owners
reaches that region. A Release frees the region its value's pointer names, and
a Release of an immediate frees nothing.

A value reaches the region its pointer names. A region that is not freed
reaches each region its value holds a pointer to. A freed region reaches no
further.

## The invariants

Leek checks the first invariant at each read of a register. A step that reads
a register whose value reaches a freed region draws `:stale`, at that step. A
Release and a jump's arguments give no use ([the points](../../docs/spec/points.md)),
so neither draws one.

For the second invariant, the roots are the registers of the frame. A region
is reached when a root's value reaches it. Leek checks after each step that
writes over a register that held a pointer, and when the entry function
returns, with the result as the only root. Each region that is neither freed
nor reached draws `:unreached` once.

## The kinds

Leek runs one function, so a call is a kind with no rule yet. Each register
the kinds below read is a read under the first invariant, but for a Release's
value and a jump's arguments.

| Kind | What leek does |
|------|----------------|
| Param | writes argument `:index` into `:dst` |
| Const | writes `:value` into `:dst` |
| MakeArrayMut | makes a region whose value is an array of `:elements`, and writes its pointer into `:dst` |
| List | makes a region whose value is a pair of `:head` and `:tail`, and writes its pointer into `:dst` |
| First, Rest | writes the head or the tail of the pair `:pair` points to into `:dst` |
| Length | writes the number of elements of the array `:src` points to into `:dst` |
| Release | frees, as the model says |
| Jump | writes each of `:args` into the target block's parameter at its position, then runs that block |
| Branch | runs `:then-label` with `:then-args` where `:cond` is neither nil nor false, and `:else-label` with `:else-args` otherwise, as a Jump does |
| Return | ends the run with `:value` |

## Tests

Leek's tests are language tests: files named `leek-*.lisp` at the top of
[tests/lang](../../tests/lang/overview.md). Each runs a hand-built unit, built
with the helpers of [the points](../../docs/spec/points.md), and reads no
implementation artifact. Each planted fault has a twin that places the free
where the fault does not arise, and leek gives the twin no verdict.
