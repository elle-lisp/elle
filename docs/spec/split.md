# Split per state, in Datalog

<!-- audited: 2026-12-01 -->

How the steps after a join where a value is live in two states run once per state, as Datalog that runs on proof.

[Release](release.md) holds the Join clause that finds a value live in two
states, and [the ownership rules](ownership.md) state the Split per state rule
in words. One state per name ([the principles](principles.md)) decides it.

| Derived | Holds when |
|---------|------------|
| `region(v, q)` | a path from a step where the Join clause refuses `v` reaches `q`, and `v` is live at each step of the path |
| `join(q)` | more than one step leads to `q` |
| `entering(v, e, q)` | the edge from `e` to `q` enters the region of `v` from outside it, or enters a join inside it |
| `state(v, e, q, s)` | on the edge from `e` to `q`, the owners of `v` are the set `s` |
| `two(s)` | the set of owners `s` holds the fiber and a container |
| `routed(v, p, q, t)` | the edge from `p` to `q`, inside the region of `v`, enters the copy of step `q` for the state `t` |
| `copy(v, q, s)` | a path reaches the copy of step `q` for the state `s` of `v` |
| `waits(v)` | an edge enters the region of `v` from outside it in two states |

## The rules

| Rule | Datalog |
|------|---------|
| Split per state | `region(v, q) :- refused(v, q).` |
| Split per state | `region(v, q) :- region(v, p), next(p, q), live(v, q).` |
| Split per state | `entering(v, e, q) :- next(e, q), region(v, q), not region(v, e).` |
| Split per state | `entering(v, e, q) :- next(e, q), region(v, e), region(v, q), join(q).` |
| Split per state | `state(v, e, q, s) :- entering(v, e, q).` where `s` holds each `o` of `owned(v, o, [:into e q])`, and `[:into e q]` is a step on the edge that does nothing |
| Split per state | `copy(v, q, s) :- entering(v, e, q), not region(v, e), state(v, e, q, s).` |
| Split per state | `routed(v, p, q, t) :- entering(v, p, q), region(v, p), state(v, p, q, t), not two(t).` |
| Split per state | `copy(v, q, s) :- copy(v, p, s), next(p, q), region(v, q), not routed(v, p, q, t).` |
| Split per state | `copy(v, q, t) :- copy(v, p, s), routed(v, p, q, t).` |
| Split per state | `waits(v) :- entering(v, e, q), not region(v, e), state(v, e, q, s), two(s).` |

The split replaces each step `q` of the region with the step `[:split q s]`
for each `copy(v, q, s)`, and each copy holds every fact of `q`. An edge that
enters the region from outside goes to the copy of its state. An edge inside
the region into a join goes to the copy of its state where the first pass
gives that edge one state. Where the first pass gives it two, the edge carries
the states that the copies keep apart, so it stays in its copy, as does every
other edge inside the region. An edge out of the region leaves each copy for
the step it led to.

A state is the owners in order, so the copy of step 5 where `a` holds `b` is
`[:split 5 [:a]]`. Each fact names its step last, but `next` names two, and
`param`, `immutable`, `immediate`, `free`, `captured` and `passes` name none.
A fact the split does not know stops it.

The split runs in rounds, one value each. Each round runs the Join clause on
the facts the last round left, and splits a value that no round has split and
that does not wait. A value waits where an edge enters its region in two
states, as where a jump hands it a value in two states. Once a round splits
that value, a later round splits the value that waited. The rounds stop at the
first round that finds no value to split. The facts name finitely many values,
and the split adds none, so the rounds stop. Every other rule reads the facts
of the last round. So the Join clause refuses only a value whose paths enter
one copy in two states.

The state of a value on an edge depends on which jumps hand it over, and on
which captures are late. So the split reads the facts after the first passes of
[captures](capture.md) and [Hand-over at last use](handover.md). The verifier
splits nothing: a lowering copies the steps itself, so a value the region IR
leaves in two states at a join is refused ([the verifier](verifier.md)).

[Copies](copies.md) holds a unit for each shape the split runs once per state:

```lisp
(fn []
  (def {:ownership ownership} ((import "./datalog.md")))
  (def {:liveness liveness} ((import "./liveness.md")))
  (def {:two-states two-states} ((import "./release.md")))

  (defn split [facts & waits]
    "FACTS with the steps after each join where a value is live in two states run once per
     state, under the Split per state rule and each of WAITS."
    facts)

  (defn at [q s] "The copy of step Q for the state S, a sorted array of owners." [:split q s])

  {:split split :at at :fences []})
```

## Not written yet

- A result in two states, whose steps after the join lie in the caller
  ([states](states.md)).
- A value that is a parameter or a free name itself on one path, which no owner
  fact names.
