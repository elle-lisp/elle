# The kinds leek does not run yet

<!-- audited: 2026-11-29 -->

A design, not yet built: the shape of a struct, and each kind of a struct that leek has no rule for.

[The rules](rules.md) lists the kinds leek runs today, and says what a rule
and its table are. [The facts](../../docs/spec/facts.md) gives a rule to each kind
the verifier accepts, and leek has to run every one of those kinds: a unit the
verifier accepts and leek cannot run proves nothing. [Fibers](fibers.md) holds
the kinds and natives of a fiber. The kind test names each kind below as one
that waits ([the overview](overview.md)).

## Shapes

| Shape | Its items | What makes it |
|-------|-----------|---------------|
| `:struct`, `:struct-mut` | each key, then that key's value | a native |

[The overview](overview.md) says what a leaf is, and a constant makes one
today. A native's fresh result that is one heap value and no pair or array is
a leaf too, and so is a set whose elements are each an immediate. A value
with a second heap value inside it still stops leek with `:no-rule`, as
[natives](natives.md) says of a native's fresh result. A TypeOf and a type check read a struct by its
shape, as [the rules](rules.md) say of each shape leek holds today.

## The kinds

Each rule joins the module that the last column names
([the overview](overview.md)).

| Kind | What leek does | Module |
|------|----------------|--------|
| StructRest | makes a region that holds a struct of the keys of `:src` that `:exclude-keys` does not name, each pointer kept | [make](make.lisp) |
| StructGetOrNil | writes the value of `:key`, or nil where its struct has none | [read](read.lisp) |
| StructGetDestructure | writes the value of `:key`, and raises where its struct has none | [read](read.lisp) |
| StructHasKey | writes whether the struct `:src` points to holds `:key`, and false for any other value | [plain](plain.lisp) |
| Has of a struct | writes whether the struct `:obj` points to holds `:key` | [plain](plain.lisp) |

A kind that raises does so as [fibers](fibers.md) says, and stops leek with
`:bad-operand` until fibers are built.
