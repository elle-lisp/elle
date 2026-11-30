# A native in leek

<!-- audited: 2026-11-30 -->

Leek runs a Call of a native on copies of its arguments, checks the call against the native's `:spec`, and keeps what the `:spec` says.

[Leek](overview.md) says what a run answers, the error each `:reason` names,
and the file that holds each part of a native's call.

## The table of natives

Leek reads the native's `:spec` from a table of natives in the form of
`compile/primitives` ([the data form](../../docs/spec/form.md)). The module's
function takes that table, and reads `compile/primitives` itself where its
caller hands it none. A native that declares no `:spec` stops leek with
`:no-spec`. A `:spec` with a crossing or a resumed parameter, or a payload
result, stops leek with `:no-rule`, because leek runs a fiber only by the
rules of the natives of a fiber below.

## The copies

Leek calls the native itself, on a copy of each argument that points to a
region. A native may read inside its argument, so the copy of a region holds
the copy of each region its items point to. The copy of a struct is a host
struct over the copies of its keys and values, and the copy of a mutable
struct a host mutable struct over them. The copy of a leaf is the host value
its region holds. One call makes one copy for each region, so two paths to a
region reach one copy. Leek records the copy of a mutable array or a mutable
struct before it fills that copy, so a cycle ends. Leek copies a freed region as it stands,
because the read of the argument has drawn `:stale`.

An argument stops leek with `:no-rule` where it is a closure, or where its
copy would hold one at any depth. A closure here is a pointer to a closure's
region, or a closure of the host, and the native would run it outside leek. A
pointer to a cell or to a fiber value stops leek the same way, because no host
value stands for either. A native that raises an error raises it at the Call
([fibers](fibers.md)).

## The check

After the call, leek names each host value the native answered or stored. An
immediate is itself. A copy is the pointer to its region. Leek knows a copy by
`%identical?`, so two regions that hold equal values read back as two. Any
other heap value is new: the native made it.

Leek stops with `:bad-spec` where the call does not fit the `:spec`:

| The `:spec` says | The call fits when |
|------------------|--------------------|
| an immediate result | the result is an immediate |
| a fresh result | the result is new, and mutable exactly where `:mutable` says so; each copy it holds is reached from an argument at a `:returned` or a `[:stored :result]` parameter |
| `[:itself i]` | the result is argument `i` |
| an alias | the result is an immediate, or a copy reached from an argument at a `:returned` parameter |
| no parameter stored into `[:param j]` | the copy of argument `j` holds what it held before the call |
| a parameter stored into `[:param j]` | the copy of argument `j` lost no item, and each item it gained is an immediate, or a copy reached from that parameter's argument |

Here an argument reaches each region whose copy its own copy holds at any
depth, a freed region included. A struct holds each key and each value. A native that takes an element out of an
argument fails the last row, because a `:spec` cannot say a removal yet. The
check proves a `:spec` wrong on the arguments of one call, and proves none
right.

## What leek keeps

Leek keeps of a call that fits what its `:spec` says:

| The `:spec` says | What leek does |
|------------------|----------------|
| a parameter stored into `[:param j]` | writes the copy of argument `j` back into its region, and moves nothing |
| a fresh result | makes a region that holds the native's result, a pair, an array, a mutable array, a struct or a mutable struct, and gives it to the fiber |
| `[:itself i]` | writes argument `i` |
| an alias or an immediate result | writes the native's result |

A fresh result of any other shape stops leek with `:no-rule`. So does a new
value inside a fresh result, because a region holds one value: `(list 1 2)`
makes two pairs, and `struct` and `@struct` each copy a string key or an array
key into their own value.

## The natives of a fiber

A host native would run a host fiber, so leek runs each native of a fiber by
a rule of its own, which the native's name chooses. Leek reads no `:spec` for
them. A fiber value is the one value each of them takes in place of a fiber,
and any other value there raises.

| Native | What leek does |
|--------|----------------|
| `fiber/new` | makes a fiber value over its closure and its mask, with the status `:new`, and writes its pointer. The closure stays borrowed until a Move |
| `fiber/resume` | resumes the fiber with its second argument, or nil where the call hands none. A fiber that is neither `:new` nor `:paused` raises |
| `fiber/value` | writes the payload |
| `fiber/status` | writes the status |

A `fiber/new` takes a mask that is a keyword or an integer
([fibers](fibers.md)). The host's `fiber/new` checks each mask that points to
no region, and leek raises the host's error where it raises, as at nil or at
a keyword that `(signals)` does not hold. It stops leek with `:no-rule` at a closure of the host, at a mask that points
to a region, and at a third argument, which is a `:deny`. A first argument that
is no closure raises.

A resume of a `:new` fiber pushes the frame of its closure's function, on the
resume's value where that function takes one parameter, and on none where it
takes none. Any other number of parameters stops leek with `:bad-operand`. A
resume of a `:paused` fiber writes its value where the fiber parked
([fibers](fibers.md)). A resume moves nothing, because the lowering
writes `move v into f` before it ([moves](../../docs/spec/moves.md)).

## Tests

[leek-declared.lisp](../../tests/lang/leek-declared.lisp) runs each native
that declares a `:spec`, but for the natives of a fiber. It fails for a
declared native it holds no unit for, so a new declaration meets the check in
the change that adds it.
