# Borrowing in view, in Datalog

<!-- audited: 2026-11-30 -->

Where a borrowing container may go and keep its class, as Datalog that runs on proof.

[The ownership rules](ownership.md) state the Borrowing in view rule in words,
[borrowing](borrowing.md) makes a container borrowing, and
[owning](owning.md) says which parameter a callee reads as owning.

| Derived | Holds when |
|---------|------------|
| `refused(c, p)` | step `p` takes the borrowing container `c` where its class is lost |

## The rules

| Rule | Datalog |
|------|---------|
| Borrowing in view | `refused(c, p) :- store(c, z, p), borrowing(c).` and the same for `borrow(c, z, p)`, `operand(c, v, p)` and `capture(c, k, p)` |
| Borrowing in view | `refused(c, p) :- call(r, f, p), arg(c, i, p), borrowing(c), owning(f, i).` |
| Borrowing in view | `refused(c, p) :- call(r, f, p), arg(c, i, p), borrowing(c), returned(f, i), not itself(f, i), not fresh(f).` |
| Borrowing in view | `refused(y, p) :- pass(y, x, p), borrowing(y), pass(z, x, q), not borrowing(z), not immediate(z).` |
| Borrowing in view | `refused(v, p) :- return(v, p), borrowing(v), return(w, q), not borrowing(w), not immediate(w).` |

A removal takes ownership only out of an owning container, so a step that
removes needs the container's class, and the Borrowing in view rule keeps the
class where a rule reads it. A borrowing container is never stored, made an
operand or captured, so each container read out of another, or reached through
a capture, is owning. A call loses the class where its callee reads the
parameter as owning or may return it under another name ([owning](owning.md)).
A value that is a borrowing container on one path and another heap value on
another has no one class, under One state per name
([the principles](principles.md)).

In `sv`, the store of the borrowing `a` into `w` is refused. In `mix`, `r` is
`a` on one path and the fresh `b` on the other, so the pass of `a` is refused,
and with nil in place of `b` it is not. `rx` returns `a` at one exit and `b`
at the other, so the return of `a` is refused.
