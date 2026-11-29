# Natives in leek, checked

<!-- audited: 2026-11-29 -->

A design, not yet built: leek hands a native a deep copy of each argument, and checks what the native did against its `:spec`.

[Leek](overview.md) says how a Call of a native runs today: on a copy one
level deep, and with the `:spec` trusted.
[Signatures](../../docs/spec/signature.md) says what a `:spec` declares, and
[the data form](../../docs/spec/form.md) how leek reads one.

## Deep copies

A native may read inside its argument, as a comparison does. So the copy of a
region holds, for each pointer among its items, the copy of the region that
pointer names. One call makes one copy for each region, so two paths to a
region reach one copy. Leek makes the copy of a mutable region empty, records
it, and then fills it, so a cycle ends.

| An argument reaches | What leek does |
|---------------------|----------------|
| a `:leaf` | hands the host value the region holds |
| a closure or a fiber value | stops with `:no-rule`, because the native would run it outside leek |
| a cell | stops with `:no-rule`, as it does for an argument that points to one |
| a freed region | copies it as it stands; the read of the argument has drawn `:stale` |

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

Leek keeps what it keeps today, read from the deep copies: it writes each
changed mutable copy back into its region, and makes a region for a fresh
result.

## Every declared native is run

A test holds a row for each native that declares a `:spec` and is no native
of a fiber: a hand-built unit that calls it. The test fails for a declared
native with no row. So a new declaration reaches leek's check in the change
that adds it.
