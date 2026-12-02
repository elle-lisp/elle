# Removed reference, in Datalog

<!-- audited: 2026-12-01 -->

How a removal out of a container that refers to a value it does not own is refused, as Datalog that runs on proof.

[The ownership rules](ownership.md) state the Removed reference rule in words.
[Datalog](datalog.md) holds the facts and `owned`, [back](back.md) the back
stores, and [liveness](liveness.md) `defined`.

| Derived | Holds when |
|---------|------------|
| `refers(c, s)` | the store at step `s` made `c` refer to a value it does not own |
| `referring(c, p)` | a path from such a store reaches step `p`, and no step on it makes `c` again |
| `unsafe(c, p)` | the removal or overwrite out of `c` at step `p` is refused |

## The rules

| Rule | Datalog |
|------|---------|
| Removed reference | `refers(c, s) :- store(e, c, s), not owned(e, :fiber, s), not immediate(e).` |
| Removed reference | `refers(c, s) :- back(v, c, s).` |
| Removed reference | `referring(c, q) :- refers(c, s), next(s, q).` |
| Removed reference | `referring(c, r) :- referring(c, q), next(q, r), not defined(c, q).` |
| Removed reference | `unsafe(c, p) :- remove(v, c, p), referring(c, p).` |

A read names a new value, so the rules cannot say whether the value a removal
takes out of `c` is one that `c` owns or the reference. The removed value
would be released at its last use, though another owner still holds it, so
the removal is refused.

The rule reads the facts after the Borrowing container rule. A store into a
borrowing container is a borrow and makes no reference, and a removal from one
reads ([borrowing](borrowing.md)). A step that makes `c` again makes a new
value, which refers to nothing ([anew](anew.md)).

In `popback`, `b` refers to `a` after the back store at step 3, so the pop out
of `b` at step 4 is refused. Under the other rules it takes `a` out of `b`, and
releases it before its use at step 5. In `doubled`, `e` is read out of `a` and
stored into it again, so `a` refers to `e`, and the pop at step 5 is refused.
Under the other rules the pop may take out `e`, which is `b`, so `b` ends with
the pop's release and again with the release of `a`.

In `before`, the pop at step 3 comes before the store that makes `a` refer to
`e`, and is accepted. In `fresh`, each pass makes `c` again at step 1, so the
pop at step 2 reads a `c` that refers to nothing.
