# The memory model

<!-- audited: 2026-12-01 -->

What Elle's memory model means by an owner, the states a heap value passes through, and which regions are counted.

[The specification](../spec.md) places this model among its commitments, and
[the principles](principles.md) state what it promises.
[The ownership rules](ownership.md) and [signatures](signature.md) state it
form by form, and [the judgment](judgment.md) says how it decides which
programs the language accepts.

## Owners

An owner is a fiber or a container. A container is a heap value that holds
heap values, and a closure value is one: it holds what it captures, as a pair
holds its operands. A binding is not an owner, and neither is a function, a
scope or a caller.

"A fiber" and "a container" each mean a region here. An owning container's
region owns its elements' regions, which die with it, and a borrowing container
holds only borrows ([the ownership rules](ownership.md)). A fiber owns many
regions, and each is released at the last use of what it holds. An owner and
what it owns die as one unit.

A fiber value is the container of its fiber: its region owns each region the
fiber owns. So a value that a fiber still holds when its fiber value dies is
released with the fiber value. The first fiber of a program has no fiber value
that the program holds.

At each point, each heap value is in one of these states:

| State | Meaning |
|-------|---------|
| Owned | one named owner holds the value |
| Borrowed | a reader uses the value while a named owner holds it |
| Moved | the value has passed to a named owner |

## Regions

- A region's class is fixed at compile time, at its allocation site. No region
  changes class at run time, in either direction.
- An immutable value is not counted. It has one owner, named at birth. Other
  access is a borrow, another fiber's included.
- "Shared" and "single-owner" are different facts. A shared container has more
  than one reference. A single-owner container has one owner, however many
  references reach it.
- A single-owner mutable container is not counted. It and its contents die as
  one unit with the owner, internal cycles included.

## No class is counted yet

Until a class is counted, a container owns its elements or borrows them all,
and a read borrows.

These classes are candidates, and the specification holds none of them:

- A mutable container with more than one owner is counted.
- An immutable element of a mutable container may be counted where a reader
  can hold it across a point where another holder overwrites it.

A counted class enters the specification with a hand proof that it keeps the
invariants of [leek](judgment.md). It also brings a clean run of leek over
generated programs of the class, and the list of programs refused without it.

## This implementation

[The region memory model](../impl/memory.md) says what this implementation
does, and [conformance](../impl/conformance.md) says where it differs from
this model.
