# The kinds leek does not run yet

<!-- audited: 2026-11-29 -->

A design, not yet built: the shapes that new rules need, each kind leek has no rule for, and the kind test.

[The rules](rules.md) lists the kinds leek runs today, and says what a rule
and its table are. [The facts](../../docs/spec/facts.md) gives a rule to each kind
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
| `:struct`, `:struct-mut` | each key, then that key's value | a native |

[The overview](overview.md) says what a leaf is, and a constant makes one
today. A native's fresh result that is one heap value and no pair or array is
a leaf too, and so is a set whose elements are each an immediate. A value
with a second heap value inside it still stops leek with `:no-rule`, as the
overview says of a native. A TypeOf and a type check read a struct by its
shape, as [the rules](rules.md) say of each shape leek holds today.

## The kinds

Each rule joins the module that the last column names
([the overview](overview.md)).

| Kind | What leek does | Module |
|------|----------------|--------|
| StructRest | makes a region that holds a struct of the keys of `:src` that `:exclude-keys` does not name, each pointer kept | [make](make.lisp) |
| StructGetOrNil | writes the value of `:key`, or nil where its struct has none | [read](read.lisp) |
| StructGetDestructure | writes the value of `:key`, and raises where its struct has none | [read](read.lisp) |
| Has of a struct | writes whether the struct `:obj` points to holds `:key` | [plain](plain.lisp) |
| Eval | stops leek with `:no-rule`, because leek holds no compiler | [call](call.lisp) |

A BinOp, a UnaryOp, a Convert or a Compare that takes a pointer reads the copy
of its region, as a native does ([the overview](overview.md)). A kind that
raises does so as [fibers](fibers.md) says, and stops leek with `:bad-operand`
until fibers are built.
