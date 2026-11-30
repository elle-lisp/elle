# The shapes leek does not hold yet

<!-- audited: 2026-11-30 -->

A design, not yet built: the shape of a mutable struct, and the leaf that a native's fresh result can be.

[Leek](overview.md) says what a shape and a leaf are, and
[the rules](rules.md) what the rule of each kind does.

| Shape | Its items | What makes it |
|-------|-----------|---------------|
| `:struct-mut` | each key, then that key's value | `@struct`, once it declares a `:spec` |

The kinds of a struct read a `:struct-mut` as they read a `:struct`, as the VM
reads an `@struct` ([the rules](rules.md)).

A constant and a raise make a leaf today. A native's fresh result that is one heap value
and no pair, array or struct is a leaf too, and so is a set whose elements are
each an immediate. A value with a second heap value inside it still stops leek
with `:no-rule`, as [natives](natives.md) says of a native's fresh result.
