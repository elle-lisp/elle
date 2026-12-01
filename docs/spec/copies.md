# Steps run once per state

<!-- audited: 2026-12-01 -->

Hand-built units in which the split runs the steps after a join once per state, each checked against the release rules.

[Split](split.md) holds the Split per state rule, and [release](release.md)
holds the Join clause and the releases each unit checks.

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

In `nest`, the outer loop stores `v` into `acc`, and the inner loop reads it.
The first pass gives the inner loop's back edge both states, so that edge
stays in its copy, and the inner loop runs once in each copy of the outer one.
In `pp`, `a` is stored on one arm and kept on the other, and the join hands it
to `x`. So `x` waits for the round that splits `a`, and is split in the round
after. In `mc`, `b` is stored into `a` on one inner arm and into `e` on the
other. The edge out of their join carries both containers, which is one state,
so `b` does not wait.

`j` of [release](release.md) has no value in two states, so the split leaves
its facts as they are, and a fact the split does not know stops it.
