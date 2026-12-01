# Borrowing across a call, in Datalog

<!-- audited: 2026-11-30 -->

How a borrowing result and an owning parameter carry a container's class across a call, as Datalog that runs on proof.

[Signatures](signature.md) state the Borrowing result and Owning parameter
rules in words, [borrowing](borrowing.md) the class they carry, and
[view](view.md) the refusals a call reads them for.

| Fact | Holds when |
|------|------------|
| `borrower(f)` | the result of `f` is a borrowing container |
| `owning(f, i)` | `f` reads its parameter `i` as an owning container |

| Derived | Holds when |
|---------|------------|
| `named(x, y)` | the parameter `x` reaches the name `y`: itself, a block parameter it is handed to, or the result of a call that returns it itself |
| `received(v)` | a parameter reaches the name `v` |

## The rules

| Rule | Datalog |
|------|---------|
| Borrowing result | `borrower(f) :- return(v, p), borrowing(v).` |
| Borrowing result | `borrowing(r) :- call(r, f, p), borrower(f).` |
| Owning parameter | `named(x, x) :- param(x, i).` |
| Owning parameter | `named(x, y) :- named(x, w), pass(w, y, p).` |
| Owning parameter | `named(x, r) :- named(x, w), call(r, f, p), arg(w, i, p), itself(f, i).` |
| Owning parameter | `received(v) :- named(x, v).` |
| Owning parameter | `owning(f, i) :- param(x, i), named(x, y), refused(y, p).` where `refused` is the Borrowing in view rule's, with `borrowing(y)` read as `named(x, y)` |
| Owning parameter | `owning(f, i) :- param(x, i), named(x, y), remove(v, y, p).` and the same for `cross(y, p)` |
| Owning parameter | `owning(f, i) :- param(x, i), named(x, y), store(v, y, p), owned(v, :fiber, p), not received(v).` |

A call's result is a borrowing container where its callee returns one, so the
caller's rules read the class the callee's rules derived. `borrower` reads
`borrowing` after the rounds of [borrowing](borrowing.md).

A callee reads each parameter as an owning container. A removal from it takes
the value, and the callee refuses nothing the Borrowing in view rule would
refuse for a borrowing container. So a parameter is owning where the callee
removes from it, crosses it, takes it where that rule refuses a borrowing
container, or stores into it a value it made. A call refuses a borrowing
container at an owning parameter ([view](view.md)).

A store into a parameter of a value the callee received as another parameter
is the caller's own store, under the Call rule, so the caller borrows the
value where the container is borrowing. A store of a value the callee made
would put a value the container owns beside its borrows, so it makes the
parameter owning.

No native's parameter is owning. A native that removes from an argument has no
declaration ([signatures](signature.md)), and a stored or a crossing mode gives
the caller a store or a crossing of its own.

`bw` returns `a`, which borrows from `coll`, so its result is a borrowing
container. In `take`, the result `r` of `bw` is one too, so the pop reads `e`
out of it, and nothing releases `e`.

`drop1` removes from `a`, `sp` stores `a` into `w`, and `yp` crosses with `a`,
so each one's parameter is owning. `fill1` stores a fresh array into `acc`, so
`acc` is owning, and `keep1` stores its parameter `x` into `acc`, so `acc` is
not.

In `gv`, `a` is borrowing and the parameter of `drop1` is owning, so the call
is refused. In `hd`, the result of `head` is an alias of its argument, which may
be the argument under another name, so the call is refused. Where `head`
returns its argument itself, the call is accepted.

## Not written yet

- The rounds of a group for `borrower` and `owning`, as [group](group.md)
  writes them for `borrows`.
