# Nothing stranded, in Datalog

<!-- audited: 2026-12-01 -->

How a function that returns while the fiber holds a live value its result does not carry is refused, as Datalog that runs on proof.

[Signatures](signature.md) state the Nothing stranded rule in words.
[Datalog](datalog.md) holds `owned` and `dies`, [liveness](liveness.md)
`live`, and [return](return.md) the use the Return rule gives at each exit.

| Derived | Holds when |
|---------|------------|
| `stranded(v, q)` | at the exit `q`, the fiber holds `v`, which is live, and is neither the returned value nor a container the returned value dies with |

## The rules

| Rule | Datalog |
|------|---------|
| Nothing stranded | `stranded(v, q) :- return(r, p), next(p, q), owned(v, :fiber, q), live(v, q), v ≠ r, not dies(r, v, q).` |

A value live at an exit is one the result needs: the Return rule uses the
result there, and each wait keeps live what the result borrows. The caller's
fiber comes to hold the result, and every value the result dies with. Any
other value the function's fiber holds has no owner after the return, so no
release can follow the result's last use, and the function is refused. The
rule reads `owned`, `live` and `dies` alone, all derived from the function's
facts.

In `part`, `x` is read out of `a`, and the pair `r` borrows `x`, so `a` is
live at the exit and `r` does not die with it. In `held`, the closure `k`
borrows `x`, which is read out of `m`, so `m` waits for `k`. In `bag`, `a`
borrows `x` out of the parameter, so it is a borrowing container, and it
borrows `y` too, which stays the fiber's.

`inner` of [return](return.md) returns a value read out of `a`, which dies
with `a`, so nothing is stranded. In `closed`, the late capture moves `x` into
`k`. In `dead`, `a` is not live at the exit.
