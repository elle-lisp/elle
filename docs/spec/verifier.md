# The verifier's checks, in Datalog

<!-- audited: 2026-11-29 -->

How the verifier checks each release in a function of the region IR against the spec's releases, as Datalog that runs on proof.

[The judgment](judgment.md) names the verifier's three checks, and
[the facts](facts.md) gives `release(v, p)` for each Release. [Release](release.md)
derives `released(v, p, q)`, [liveness](liveness.md) derives `live`, and
[datalog](datalog.md) derives `owned`.

| Derived | Holds when |
|---------|------------|
| `ended(v, q)` | on some path to step `q`, a release has ended the region of `v` |
| `frees(v, q)` | a release of `v` lies at step `q`, or past it across only releases and edge points |

## The rules

| Rule | Statement |
|------|-----------|
| Freed once | A release is refused where the region of its value has already ended on some path to it, or where the fiber does not hold the value. |
| No use after free | A use is refused where the region of its value has ended on some path to it. |
| Borrow before release | A release is refused where the spec keeps its value live after it, so no borrow outlives the release of its owner. |
| Prompt release | A value the spec releases on the edge from p to q is refused unless its release lies at q, or past q across only releases and edge points. |

| Rule | Datalog |
|------|---------|
| Freed once | `ended(v, q) :- release(v, p), next(p, q).` |
| Freed once | `ended(x, q) :- dies(x, w, p), release(w, p), next(p, q).` |
| Freed once | `ended(x, q) :- remove(r, c, p0), owned(x, c, p0), release(r, p), next(p, q).` |
| Freed once | `ended(x, q2) :- ended(x, q), next(q, q2), not defined(x, q).` where `defined` is `alloc`, `read`, `remove` or `pass` |
| Freed once | `twice(v, p) :- release(v, p), ended(v, p).` |
| Freed once | `foreign(v, p) :- release(v, p), not owned(v, :fiber, p).` |
| No use after free | `stale(v, p) :- use(v, p), ended(v, p).` |
| Borrow before release | `early(v, p) :- release(v, p), next(p, q), live(v, q).` |
| Prompt release | `late(v, p, q) :- released(v, p, q), not frees(v, q).` |
| Prompt release | `frees(v, q) :- release(v, q).` |
| Prompt release | `frees(v, q) :- release(w, q), next(q, r), frees(v, r).` |
| Prompt release | `frees(v, e) :- edge(e), next(e, r), frees(v, r).` where `edge(e)` holds for each point `[:edge p l]` |

`ended` is the `gone` of [captures](capture.md), read from the function's own
releases in place of the spec's. It holds where the region has ended on some
path, so a release or a use that a rule refuses is wrong on that path. A value
stored into a container dies with it, so its region ends with the container's
release.

`released`, `live` and `owned` are the spec's own, derived from the function's
other facts. A Release gives no use ([the points](points.md)), so the spec
places each release on the edge into the step that holds it. Prompt release
then makes each path that holds a value release it, and Freed once makes it
release the value once.

An edge point holds no step, so a release on the edge to a block that takes
parameters lies at the first step of that block.

## The facts the spec reads

The verifier reads a function's facts after these rules, in this order:

| Order | Rules | Document |
|-------|-------|----------|
| 1 | the Call and Returned itself rules, and the Return rules that read a callee, under the callees' claimed signatures | [borrows](borrows.md) |
| 2 | the Return rule's use at each exit | [return](return.md) |
| 3 | the Crossing a fiber pass, after the first pass of captures | [crossing](crossing.md) |
| 4 | every wait, and the Fresh result that borrows wait | [capture](capture.md) |

Each claimed signature names its callee as [the callees](callees.md) do.

## What it answers

`verify` takes a unit in [the data form](form.md) and the callees' claimed
signatures, and answers one struct per function of the unit, in the unit's
order:

| Key | Value |
|-----|-------|
| `:id`, `:name` | as the function gives them |
| `:refused` | each refusal of [refused](refused.md), as [the facts](facts.md) gives it |
| `:twice`, `:foreign` | `[v p]` for each release the Freed once rule refuses |
| `:stale` | `[v p]` for each use the No use after free rule refuses |
| `:early` | `[v p]` for each release the Borrow before release rule refuses |
| `:late` | `[v p q]` for each release the Prompt release rule finds missing |

The verifier accepts a function where each of these keys but `:id` and `:name`
holds nothing.

## Not written yet

- The Sink and Owner not passed rules, and an instance's sunk parameters and
  owners. They wait until [the data form](form.md) names the instance a call
  calls. A sink the verifier derives at a call is sound only where the call
  names the sunk instance.
- The Payload and Resume replaces rules.
- The check of a function against its own claimed signature.
- The refusals of [the ownership rules](ownership.md) over a function's facts.
