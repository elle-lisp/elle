# The kinds leek does not run yet

<!-- audited: 2026-11-29 -->

A design, not yet built: the shapes and the owner that new rules need, each kind leek has no rule for, a step limit, and the kind test.

[Leek](overview.md) lists the kinds it runs today, and says what a rule and
its table are. [The facts](../../docs/spec/facts.md) gives a rule to each kind
the verifier accepts, and leek has to run every one of those kinds: a unit the
verifier accepts and leek cannot run proves nothing. [Fibers](fibers.md) holds
the kinds and natives of a fiber.

## The kind test

The two tables of rules are data, so a test reads their keys. That test holds
every kind the lowerer gives to one of two lists: the keys of the tables, or
the kinds [refused](../../docs/spec/refused.md) names. It is an implementation
test, because it reads the lowerer's own list of kinds.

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

Each rule joins the module that the last column names
([the overview](overview.md)). The rule of ValueConst is in
[plain](plain.lisp) today, and it moves to [make](make.lisp).

| Kind | What leek does | Module |
|------|----------------|--------|
| ValueConst of a heap value | writes the pointer to the constant's region | [make](make.lisp) |
| MaterializeConst | makes a region that holds a fresh copy of its template | [make](make.lisp) |
| MakeCaptureCell | makes a `:cell` that holds `:value` | [make](make.lisp) |
| LoadCaptureCell | writes the value the cell holds | [read](read.lisp) |
| StoreCaptureCell | writes `:value` over the cell's value, which keeps its owner | [own](own.lisp) |
| Freeze, ArraySliceFrom, StructRest | makes a region that holds an immutable copy of the items it reads, each pointer kept | [make](make.lisp) |
| FirstOrNil, RestOrNil, ArrayMutRefOrNil, StructGetOrNil | writes the element, or nil where its container has none | [read](read.lisp) |
| FirstDestructure, RestDestructure, ArrayMutRefDestructure, StructGetDestructure | writes the element, and raises where its container has none | [read](read.lisp) |
| ArrayMutPush | runs as a Call of the native `%push-array-mut` | [call](call.lisp) |
| ArrayMutLen | writes the number of elements | [plain](plain.lisp) |
| BinOp, UnaryOp, Convert, Compare | writes what the host's own operation gives for `:op` | [plain](plain.lisp) |
| Identical | writes whether its operands are one immediate or one region | [plain](plain.lisp) |
| Has, TypeOf, and each type check | writes what the shape, or the host value of a `:leaf`, answers | [plain](plain.lisp) |
| CheckSignalBound | reads its operand, and checks nothing | [plain](plain.lisp) |
| SuspendingCall | runs as a Call | [call](call.lisp) |
| Unreachable | stops leek with `:bad-operand` | [flow](flow.lisp) |
| Eval | stops leek with `:no-rule`, because leek holds no compiler | [call](call.lisp) |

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
