# The ownership rules

<!-- audited: 2026-12-01 -->

The rules that say who owns each heap value at each point of a program, and which programs the language refuses.

[The memory model](memory.md) defines an owner, a borrow and a move.
[Signatures](signature.md) holds the rules for a call and a return, and
[the judgment](judgment.md) says how the rules decide acceptance.
[Datalog](datalog.md) and the documents it names write them as Datalog, and
[the principles](principles.md) govern them.

## Values and containers

| Rule | Statement |
|------|-----------|
| Unheld value | A value that no container holds is owned by its fiber, and it is released at its last use. |
| Read | A read of a name, or of an element out of a container, borrows the value from its owner. |
| Store | A store into a container moves a value its fiber owns to that container, and a name that still reaches the value then borrows it from the container. |
| Store inside a unit | A store into a container of a value its fiber does not own is accepted only when the value's region already dies with that container's region, and any other such store is refused. |
| Back reference | A store of a value its fiber owns into a container that dies with the value moves nothing. The container refers to the value inside the unit, and the value is released no earlier than the death of that container. |
| Removal | A removal or an overwrite takes a value out of its container, and the fiber that does it then owns the value, so the value is released at its last use. |
| Removal waits | A value taken out of a container is released no earlier than the last use of each value that borrowed from the container's unit at the removal. Values under a parameter, a capture or a definition count as one unit. |
| Removed reference | A container that a store made refer to a value, under the Store inside a unit rule or the Back reference rule, holds a reference it does not own. A removal or an overwrite out of that container is refused, since the value taken out may be the reference. |
| Made anew | A step that makes or takes out a value ends each hold on the value made before under its name. |
| Internal reference | A reference that a store makes under the Store inside a unit rule is a borrow that lasts while its container lives, so a value removed from a unit is released no earlier than the death of every container that still refers to it. |
| Container waits | A container is released no earlier than the last use of any value borrowed from it. |
| Borrow before release | A borrow ends before its owner releases the value, and a program where a borrow can outlive that release is refused. |
| Allocation operand | An immutable value borrows each heap operand its fiber does not own from that operand's owner, and that owner's release waits for the value's last use; every other heap operand is stored. |
| Copy | A step that copies a container makes a value that holds what its source holds. Where the fiber holds the source and uses it no more, the copy takes what the source held and the source is no more. Elsewhere the copy borrows from the source: a removal out of the copy reads, and a removal out of the source waits for the copy. |
| Waits follow a store | Where a container holds a value, each wait on what the value borrows holds while that container is live, or while a container that holds it is. |
| Borrowing container | A container that a step builds from its operands is borrowing where the Store inside a unit rule would refuse a store into it. A store into it then borrows the value, whose owner waits for it, and a removal from it reads. |
| Borrowing in view | A step that stores a borrowing container, makes it an operand or captures it is refused. So is a call that passes it to an owning parameter, or to one its callee may return under another name. A value that is a borrowing container on one path and another heap value on another is refused. |

The Back reference rule is what admits a cycle inside one owner: after
`(push a b)`, `(push b a)` leaves the fiber holding `a`, and `b` refers to it.
[Back](back.md) writes it as Datalog, and [reference](reference.md) the
Removed reference rule.
The Store inside a unit rule admits a reference from a container to a value
that already dies with it, and no other. It refuses `(push acc item)` where
`acc` is a parameter and `item` is `(get coll i)`, a heap value. The element is borrowed from `coll`, so its
region does not die with the region of `acc`. Where a step of the function
builds `acc`, the Borrowing container rule makes it borrow `item` instead, as
the Allocation operand rule makes `(pair (first c) acc)` borrow over a list.
[View](view.md) says why a borrowing container stays where its class
is read.

A unit is a value its fiber holds, with each value that dies with it. A read
names a new value, so the rules cannot say which member of a unit a removal
takes out. Take `(def e1 (get a 0))`, `(def x (get e1 0))` and
`(def e2 (get a 0))`. The value that `(pop e2)` takes out may be `x`, so it
waits for the last use of `x`. Nor can a function say whether two values it did
not make lie in one container, so those values count as one unit.

A value borrows from a unit where a member of the unit would stay live if that
value alone were used ([the principles](principles.md)). So the Removal waits
rule covers a value read out of the unit, a copy of a member, an immutable
value with an operand there, and a call's result that borrows from an argument
there. The container itself holds the removed value no more, and neither does
a container it dies with, so a use of either holds no release.

`freeze`, `thaw` and a rest pattern over an array or a struct each make a copy,
and so does a call to a native that declares one
([signatures](signature.md)). The Copy rule chooses once, in a first pass, as
the Hand-over at last use rule does. A mutable copy that borrows is a borrowing
container, and an immutable one borrows as the Allocation operand rule says.
So after `(def s (freeze m))`, the value that `(pop m)` takes out waits for the
last use of `s`.

[Removal](removal.md) writes the Removal waits rule for each member of the
unit. No document writes the Copy rule as Datalog yet, nor the wait for a value
that borrows from the unit and is no member of it.

## Closures and parameters

| Rule | Statement |
|------|-----------|
| Immutable capture | A closure borrows each immutable value it captures. Where the closure is live past the release of a value its fiber owns, the capture is a store under the Store rule, and elsewhere the value's owner waits for the closure's last use. |
| Mutable capture | A closure borrows a mutable value it captures where that borrow ends before the value's owner releases it, and otherwise the capture is a store under the Store rule and the Store inside a unit rule. |
| Closure handed over | Where a jump hands a closure k to x, the Mutable capture and Borrow before release rules count k live wherever x carries it and is live. |
| Parameter inheritance | A fiber made in a parameterize body captures each value the body binds, under the Immutable capture and Mutable capture rules, and a read of the parameter borrows the value from its owner. |

Where an implementation dissolves a closure, its captures are reparented, not
lost.

Two closures that each capture one mutable value late are refused. The first
capture moves the value into its closure, so the second stores a value its
fiber does not own, and the Store inside a unit rule refuses it. That is the
closure-as-module pattern over mutable state, and it waits for a counted
class.

## Control flow

| Rule | Statement |
|------|-----------|
| Join | Where paths join, each value is in one state, and a value that one path moves and another keeps is released on the path that keeps it, at its last use there. |
| Split per state | Where paths join with a value live in two states, the steps from the join to the value's last use run once per state, and each path enters the copy of its own state. |
| Recur | A recur hands each new value to the next pass as a call hands an argument to a parameter, and a value the previous pass reached is released at its last use, which may lie inside the new values. |
| Hand-over at last use | A jump hands y to the block parameter x where y is dead after it, and elsewhere x is read out of y. |
| Waits follow a hand-over | Where a jump hands y to x at y's last use, x carries y on each path from the jump, and each wait on y holds while x carries it and is live. |
| Unused parameter | A value handed to a block parameter that no later step uses is released on the edge after the jump. |
| Made again while live | A step that makes a value again while the value it made before is still live is refused. |
| Break | A break hands its value to the consumer of the block it leaves, as a return hands its value to the caller. |
| Eval | An eval borrows its datum for the call and returns a fresh value. |

An eval that passes an environment binds each entry to the caller's own value,
so the code it evaluates can return that value, store into it, or capture it.
That code is a callee whose signature the compiler cannot read, so
[signatures](signature.md) refuse the eval.

## Crossing a fiber

`try` and `protect` run their body in a new fiber, so an emitted error always
crosses a fiber. No rule of its own covers an emit.

One rule governs a crossing, and it is a target
([the judgment](judgment.md)). A value passes to a holder whose hold is not
nested inside the giver's only by a move, and only its owner can move it. A
resume moves its value, even into a fiber value whose hold is nested inside
the giver's. The child's code owns the value a resume hands it, whichever
fiber resumes it, so no resume can lend.

| Rule | Statement |
|------|-----------|
| Fiber value | The region of a fiber value owns each region its fiber owns, so a value the fiber still holds dies with the fiber value. |
| Fiber body | `fiber/new` stores its closure into the fiber value it makes, under the Store rule. |
| Fiber result | A fiber's body hands its result to the fiber value as an emit hands a payload, and the rule for a crossing governs it. |
| Raise | A step that raises makes the error value and emits it as `:error`. Each value its fiber holds stays held, until a resume runs the fiber on or the fiber value dies. |
| Payload | The fiber value holds the payload a resume leaves. A read of the payload takes it out where the fiber owns the fiber value and nothing reads the payload again before the next resume, and elsewhere borrows it. |
| Resume replaces | A resume ends the fiber value's hold on each value it held, and the payload the resume leaves is none of those values. |

Under the Fiber value rule an emit changes no owner, because the fiber value
already owns the payload its fiber emits. A resume gives its value to the
fiber value, and a read that takes the payload out gives the payload to the
reader's fiber ([moves](moves.md)).

`fiber/new` stores its closure into the fiber value it makes, as its signature
says. So the closure is live while the fiber value is, under the Waits follow a
store rule, and the Immutable capture and Mutable capture rules read each
capture against the fiber value's last use.

[Payload](payload.md) writes the Payload rule as Datalog, and
[replace](replace.md) the Resume replaces rule. No document writes the Fiber
value, Fiber body, Fiber result or Raise rule as Datalog yet.

## Not decided

- Whether a fiber's body may return a value its fiber does not own, as a
  borrow through its closure. The Fiber result rule refuses it.
- What holds a payload that passes a fiber whose mask does not catch it.
