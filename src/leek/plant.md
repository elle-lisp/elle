# Planting faults

<!-- audited: 2026-11-29 -->

Planting writes each fault a clean unit can hold, names the verdict leek has to give for it, and checks that leek gives that verdict.

[The judgment](../../docs/spec/judgment.md) states the property of leek's
corpus, and its generator waits for the verifier. Planting is the half of that
property that needs no verifier. [Leek](overview.md) gives the verdicts, and
[plant.lisp](plant.lisp) holds the two functions below.

## A clean unit

A unit is clean on its arguments where leek runs it to a result and gives no
verdict. Each twin in leek's tests is a clean unit.

## The plants

`(plants unit answer)` reads a clean unit and the answer leek gave for it,
with its `:regions`. It answers one struct for each plant:

| Key | Value |
|-----|-------|
| `:fault` | `:deleted`, `:doubled` or `:early` |
| `:unit` | the planted unit |
| `:expect` | the keys of the verdict that the planted unit has to draw |

A plant stands at a Release that freed a region in the clean run. A Release
that freed nothing has no plant, because its fault changes no run. A fault that
has to draw a verdict for each region the Release freed has one plant for each
of those regions, and they hold one unit.

| `:fault` | The planted unit | `:expect` |
|----------|------------------|-----------|
| `:deleted` | the unit without the Release | `:unreached`, for each region the Release freed |
| `:doubled` | the Release written twice | `:twice` at the second, with the first as `:freed`, for each region the Release freed |
| `:early` | the Release moved to stand before the last step of its block that reads its register | `:stale` at that step, with that register |

A step reads a register where [the points](../../docs/spec/points.md) give it a
use of that register. A Release with no earlier read of its register in its
block has no early free. A planted unit keeps the order of its allocations, so
a region keeps its number.

## The law

For each clean unit, and each plant of it, leek gives a verdict that holds
every key of `:expect`. A deleted free also meets the law where another step
of the planted run frees its region, because the run leaves no region
unfreed. The free of a fiber value is such a step: it frees what its fiber
owns and has not freed ([leek](overview.md)).

`(unmet unit args fuel)` runs `unit` on `args`, then each plant of it for at
most `fuel` steps. It answers each plant that breaks the law: one whose run
draws no such verdict, passes the limit, or stops for any other reason. A unit
that is not clean on `args` is the error `{:error :leek :reason :not-clean}`.

[leek-plant.lisp](../../tests/lang/leek-plant.lisp) runs the law over each
clean unit of leek's tests. [clean.lisp](../../tests/lang/leek/clean.lisp)
names those units, so a test that adds a twin adds it there.

## With the verifier

Not built: the generator of [the judgment](../../docs/spec/judgment.md) gives
the law each unit the verifier accepts. It also asks the verifier to refuse
each plant.
