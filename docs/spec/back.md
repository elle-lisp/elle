# Back reference, in Datalog

<!-- audited: 2026-12-01 -->

How a store of a value into a container that dies with it moves nothing and makes a reference, as Datalog that runs on proof.

[The ownership rules](ownership.md) state the Back reference rule in words.
[Datalog](datalog.md) holds the facts, `owned` and `dies`, and
[liveness](liveness.md) holds `reached`.

| Derived | Holds when |
|---------|------------|
| `back(v, c, p)` | the store of `v` into `c` at step `p` is a back store: the fiber holds `v`, and `c` dies with `v` |
| `stored(v, c, p)` | the store of `v` into `c` at step `p` is no back store |

## The rules

| Rule | Datalog |
|------|---------|
| Back reference | `back(v, c, p) :- store(v, c, p), owned(v, :fiber, p), dies(c, v, p).` |
| Back reference | `stored(v, c, p) :- store(v, c, p), not back(v, c, p).` where the Store rule reads `stored` in place of `store` |
| Back reference | `live(v, p) :- back(v, c, s), remove(r, d, p0), dies(c, d, p0), reached(r, p).` |

`back` negates through `owned`, and `owned` reads the stores, so the rule runs
in rounds. Each round derives `owned` from the stores the round before left,
and takes each back store it finds out of them. The stores left fall each
round, so the rounds stop at the first round that finds none
([the principles](principles.md)).

A back store leaves `c` referring to `v` inside the unit. While `c` stays in
the unit, Container waits keeps `v` live through each use of `c`, since `c`
dies with `v`. A removal can take `c` out under a new name: `r`, taken out of
`d`, may be `c` or hold it wherever `c` dies with `d`. So `v` waits while `r`
is reached, and is released no earlier than the death of `c`.

`rooted` answers the facts after the rounds, each back store under `:back`,
and `back` is the wait for liveness. The verifier runs the rounds after the
crossing pass ([the verifier](verifier.md)), and [capture](capture.md) runs
the wait beside every other.

In `knot`, the push at step 2 moves `b` into `a`, so `b` dies with `a`, and
the push at step 3 is a back store. The fiber keeps `a`, which is released
after its use at step 4, and `b` dies with it. Under the Store rule alone, `a`
moves into `b`, no chain of owners reaches the fiber, and nothing is released.

In `later`, `r` is taken out of `a` at step 4, and may be `b`, which refers to
`a`. `x` is read out of `r`, so it may be `a` itself. `a` waits while `r` is
reached, and both are released after the use of `x` at step 6. Without the
wait, `a` is released after the removal.
