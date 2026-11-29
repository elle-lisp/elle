# Planting faults

<!-- audited: 2026-11-29 -->

A design, not yet built: a module that plants each fault a clean unit can hold, and names the verdict leek has to give.

[The judgment](../../docs/spec/judgment.md) states the property of leek's
corpus, and its generator waits for the verifier. Planting is the half of that
property that needs no verifier. [Leek](overview.md) gives the verdicts.

## A clean unit

A unit is clean on its arguments where leek runs it to a result and gives no
verdict. Each twin in leek's tests is a clean unit.

## The plants

`(plants unit answer)` reads a clean unit and the answer leek gave for it,
with its `:regions` ([the overview](overview.md)). It answers one struct for
each plant: `:unit` holds the planted unit, and `:expect` the keys of the
verdict that unit has to draw.

A plant stands at a Release that freed a region in the clean run. A Release
that freed nothing has no plant, because its fault changes no run.

| Fault | The planted unit | `:expect` |
|-------|------------------|-----------|
| a deleted free | the unit without the Release | `:unreached` for each region the Release freed |
| a doubled free | the Release written twice | `:twice` at the second, for each region the Release freed |
| an early free | the Release moved to stand before the last step of its block that reads its register | `:stale` at that step, with that register |

A Release with no earlier read of its register in its block has no early
free. A planted unit keeps the order of its allocations, so a region keeps its
number.

## The law

For each clean unit, and each plant of it, leek gives a verdict that holds
every key of `:expect`. The law runs with a step limit, and a plant that
passes the limit fails it.

One test file runs the law over each clean unit of leek's tests. A helper
file names those units, so a test that adds a twin adds it there.

## With the verifier

The generator of [the judgment](../../docs/spec/judgment.md) gives the law
each unit the verifier accepts. It also asks the verifier to refuse each plant.
