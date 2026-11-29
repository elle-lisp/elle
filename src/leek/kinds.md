# The kinds leek does not run yet

<!-- audited: 2026-11-29 -->

A design, not yet built: one rule per kind in a table, the shapes and the owner those rules need, and a step limit.

[Leek](overview.md) lists the kinds it runs today.
[The facts](../../docs/spec/facts.md) gives a rule to each kind the verifier
accepts, and leek has to run every one of those kinds: a unit the verifier
accepts and leek cannot run proves nothing. [Fibers](fibers.md) holds the
kinds and natives of a fiber.

## One rule per kind

Each rule is a function of a step, and a module of rules answers a struct
from each kind it runs to that kind's rule. [kinds.lisp](kinds.lisp) joins
those structs, refuses a kind that two modules name, and looks a step's kind
up. A kind with no entry stops leek with `:no-rule`.

A step is a struct that `step` builds once for each instruction:

| Key | Value |
|-----|-------|
| `:node`, `:kind`, `:at` | the instruction, its kind and its point |
| `:heap`, `:frame` | the regions, and the frame the step runs on |
| `:use` | reads a register under the first invariant |
| `:write` | writes the instruction's `:dst` |
| `:shaped` | reads a register that has to point to one of a set of shapes |

The rules move out of [kinds.lisp](kinds.lisp) by family, before a kind is
added, because that file passes its size cap with the kinds below:

| Module | The kinds it runs |
|--------|-------------------|
| `make.lisp` | each kind that makes a region |
| `read.lisp` | each kind that reads an element, a capture or a cell |
| `own.lisp` | Move, Release, Pop and StoreCaptureCell |
| `plain.lisp` | each kind whose result is an immediate |
| `call.lisp` | Call, TailCall and SuspendingCall |

The table is data, so a test reads its keys. That test holds every kind the
lowerer gives to one of two lists: the keys of the table, or the kinds
[refused](../../docs/spec/refused.md) names. It is an implementation test,
because it reads the lowerer's own list of kinds.

## Shapes

| Shape | Its items | What makes it |
|-------|-----------|---------------|
| `:cell` | one value | MakeCaptureCell |
| `:struct`, `:struct-mut` | each key, then that key's value | a native, and a struct constant |
| `:leaf` | none: the region holds one host value that holds no heap value | a string, a set or bytes that a native or a constant makes |

A fresh result that is one heap value and no pair or array is a `:leaf`. A
value with a second heap value inside it still stops leek with `:no-rule`,
as [the overview](overview.md) says of a native.

## The outside

A heap constant belongs to no fiber of the run. Its region has the owner
`:outside`: one region for each constant, made the first time a ValueConst
loads it, and compared with `identical?`.

| Step | On a region the outside owns |
|------|------------------------------|
| a Move | refused, because the running fiber does not own it |
| a free that reaches it | stops leek with `:bad-operand` |
| the sweep | gives no `:unreached` |

A constant that is a closure of the host is no region. A call to one stops
leek with `:no-rule`, until a unit can name the functions of another unit.

## The kinds

| Kind | What leek does |
|------|----------------|
| ValueConst of a heap value | writes the pointer to the constant's region |
| MaterializeConst | makes a region that holds a fresh copy of its template |
| MakeCaptureCell | makes a `:cell` that holds `:value` |
| LoadCaptureCell | writes the value the cell holds |
| StoreCaptureCell | writes `:value` over the cell's value, which keeps its owner |
| Freeze, ArraySliceFrom, StructRest | makes a region that holds an immutable copy of the items it reads, each pointer kept |
| FirstOrNil, RestOrNil, ArrayMutRefOrNil, StructGetOrNil | writes the element, or nil where its container has none |
| FirstDestructure, RestDestructure, ArrayMutRefDestructure, StructGetDestructure | writes the element, and raises where its container has none |
| ArrayMutPush | runs as a Call of the native `%push-array-mut` |
| ArrayMutLen | writes the number of elements |
| BinOp, UnaryOp, Convert, Compare | writes what the host's own operation gives for `:op` |
| Identical | writes whether its operands are one immediate or one region |
| Has, TypeOf, and each type check | writes what the shape, or the host value of a `:leaf`, answers |
| CheckSignalBound | reads its operand, and checks nothing |
| SuspendingCall | runs as a Call |
| Unreachable | stops leek with `:bad-operand` |
| Eval | stops leek with `:no-rule`, because leek holds no compiler |

A BinOp, a UnaryOp, a Convert or a Compare that takes a pointer reads the deep
copy of its region ([natives](natives.md)). A kind that raises does so as
[fibers](fibers.md) says, and stops leek with `:bad-operand` until fibers
are built.

## The step limit and the answer

`(leek unit args :fuel n)` runs at most `n` steps, and then stops with the
reason `:fuel`. Without `:fuel` a run has no limit. The arguments are one
array, so that an option has a place to stand.

The answer gains `:regions`: one struct for each region the run made, in the
order it made them. `:made` is the point that made the region, and `:freed`
the point that freed it, or nil. [Planting](plant.md) reads it to find the
Release that freed each region.

## The split of the heap

[heap.lisp](heap.lisp) keeps the regions, their owners, a Move and a free.
The walk of what a value reaches, the read check and the sweep move to
`reach.lisp`, which holds both invariants and nothing else.
