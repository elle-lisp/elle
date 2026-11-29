# Natives in leek, checked

<!-- audited: 2026-11-29 -->

A design, not yet built: leek checks what a native did to the copies of its arguments against the native's `:spec`.

[Leek](overview.md) says how a Call of a native runs today: on a copy of each
argument, and with the `:spec` trusted.
[Signatures](../../docs/spec/signature.md) says what a `:spec` declares, and
[the data form](../../docs/spec/form.md) how leek reads one. A copy that would
hold a fiber value stops leek with `:no-rule`, as one that would hold a
closure does, once leek holds a fiber value ([fibers](fibers.md)).

## Reading back

After the call, leek names each host value the native answered or stored:

| The host value | Its name |
|----------------|----------|
| an immediate | itself |
| a copy, by `%identical?` | the pointer to the region it copies |
| any other heap value | new: the native made it |

A new value is kept only as a fresh result, and it has to hold no second new
value ([the overview](overview.md)).

## The check

Leek stops with the reason `:bad-spec`, and the native's name, where the call
does not fit its `:spec`:

| The `:spec` says | The call fits when |
|------------------|--------------------|
| an immediate result | the result is an immediate |
| a fresh result | the result is new, and it is mutable exactly where `:mutable` says so |
| a fresh result | each copy the result holds is reached from an argument at a `:returned` or a `[:stored :result]` parameter |
| `[:itself i]` | the result is the copy of argument `i` |
| an alias | the result is an immediate, or a copy reached from an argument at a `:returned` parameter |
| nothing stored into the parameter `j` | the copy of argument `j` holds what it held before the call |
| a parameter stored into `[:param j]` | the copy of argument `j` lost nothing, and each item it gained is that parameter's argument or reached from it |

The last two rows read every mutable copy of the call, the copies of nested
regions included. A native that takes an element out of an argument fails the
last row, because a `:spec` cannot say a removal yet.

The check proves a `:spec` wrong on the arguments of one call. It does not
prove a `:spec` right.

## What leek keeps

Leek keeps what it keeps today: it writes each changed mutable copy back into
its region, and makes a region for a fresh result.

## Every declared native is run

A test holds a row for each native that declares a `:spec` and is no native
of a fiber: a hand-built unit that calls it. The test fails for a declared
native with no row. So a new declaration reaches leek's check in the change
that adds it.
