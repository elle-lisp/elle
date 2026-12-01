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
| `copy(v, q, s)` | a path reaches the copy of step `q` for the state `s` of `v` |

## The rules

| Rule | Datalog |
|------|---------|
| Split per state | `region(v, q) :- refused(v, q).` |
| Split per state | `region(v, q) :- region(v, p), next(p, q), live(v, q).` |
| Split per state | `entering(v, e, q) :- next(e, q), region(v, q), not region(v, e).` |
| Split per state | `entering(v, e, q) :- next(e, q), region(v, e), region(v, q), join(q).` |
| Split per state | `state(v, e, q, s) :- entering(v, e, q).` where `s` holds each `o` of `owned(v, o, [:into e q])`, and `[:into e q]` is a step on the edge that does nothing |
| Split per state | `copy(v, q, s) :- entering(v, e, q), not region(v, e), state(v, e, q, s).` |
| Split per state | `copy(v, q, s) :- copy(v, p, s), next(p, q), region(v, q), not entering(v, p, q).` |
| Split per state | `copy(v, q, t) :- copy(v, p, s), entering(v, p, q), state(v, p, q, t).` |

The split replaces each step `q` of the region with the step `[:split q s]`
for each `copy(v, q, s)`, and each copy holds every fact of `q`. An edge that
enters the region goes to the copy of its state, and an edge inside the region
stays in its copy. An edge out of the region leaves each copy for the step it
led to. A state is the owners in order, so the copy of step 5 where `a`
holds `b` is `[:split 5 [:a]]`. Each fact names its step last, but `next`
names two, and `param`, `immutable`, `immediate`, `free`, `captured` and
`passes` name none. A fact the split does not know stops it.

The split runs in rounds, one value each. Each round runs the Join clause on
the facts the last round left, and splits a value that no round has split. The
facts name finitely many values, and the split adds none, so the rounds stop.
Every other rule reads the facts of the last round. So the Join clause refuses
only a value whose paths enter one copy in two states.

The state of a value on an edge depends on which jumps hand it over, and on
which captures are late. So the split reads the facts after the first passes of
[captures](capture.md) and [Hand-over at last use](handover.md). The verifier
splits nothing: a lowering copies the steps itself, so a value the region IR
leaves in two states at a join is refused ([the verifier](verifier.md)).

In `j2` of [release](release.md), `a` holds `b` on the edge from step 3 and the
fiber holds it on the edge from step 4. So step 5 has a copy for each, and `b`
is released after the copy the fiber holds it in. The loop in `l` enters its
head with `v` held by the fiber, and comes back with `v` held by `acc`. So the
split peels the first pass, and `v` is released on the exit from that pass
alone.

In `kv` of [Hand-over at last use](handover.md), `r` is read out of `v` on one
path and handed `w` on the other, and `r` is released in the copy that holds
`w`. In `lv`, each pass after the first hands `x` a fresh value, so the head
has a copy for the first pass and one for the rest. In `bk2` and `l4` of
[recur](recur.md), and `ck` of [closure](closure.md), each value is in one
state in each copy.

## Not written yet

- A result in two states, whose steps after the join lie in the caller
  ([states](states.md)).
- A value that is a parameter or a free name itself on one path, which no owner
  fact names.
