# The verifier's checks, in Datalog

<!-- audited: 2026-12-01 -->

How the verifier checks each release in a function of the region IR against the spec, and refuses what the ownership rules refuse.

[The judgment](judgment.md) names the verifier's checks, and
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
| 3 | the Payload and Resume replaces rules | [payload](payload.md), [replace](replace.md) |
| 4 | the Borrowing container and Borrowing result rules | [borrowing](borrowing.md), [owning](owning.md) |
| 5 | the Crossing a fiber pass, after the first pass of captures | [crossing](crossing.md) |
| 6 | every wait, and the Fresh result that borrows wait | [capture](capture.md) |

Each claimed signature names its callee as [the callees](callees.md) do, and
`:claimed` lists each closure the claims cover ([refused](refused.md)). The
verifier names the old payload that the Payload rule calls `[:out p]` by the
`:out` register `o` of the resume at `p`:
`remove(o, c, p) :- remove([:out p], c, p), out(o, p).`

## The ownership refusals

A function is refused where the ownership rules refuse the facts the spec reads.

Each refusal below is the function its document defines, as
[the principles](principles.md) require, run on the facts, the owners and the
liveness the checks read.

| Key | Value | Rule | Document |
|-----|-------|------|----------|
| `:unit` | `[v c p]` | Store inside a unit | [datalog](datalog.md) |
| `:again` | `[v p]` | Made again while live | [again](again.md) |
| `:join` | `[v p]` | Join, its clause for a container and its clause for a parameter itself | [release](release.md), [states](states.md) |
| `:outlives` | `[x k q]` | Borrow before release, for a closure that outlives its capture | [closure](closure.md) |
| `:crossing` | `[y p]` | Crossing a fiber | [crossing](crossing.md) |
| `:borrowing` | `[c p]` | Borrowing in view | [view](view.md) |
| `:removing` | `[x p]` | Removing call | [removing](removing.md) |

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
| `:unit`, `:again`, `:join`, `:outlives`, `:crossing`, `:borrowing`, `:removing` | each refusal of the ownership rules, as the table above gives it |

The verifier accepts a function where each of these keys but `:id` and `:name`
holds nothing.

[Accepted](accepted.md) holds units the checks accept, [faults](faults.md) a
unit for each fault they refuse, and [taken](taken.md) a unit for each value
the fiber comes to hold:

```lisp
(fn []
  (def proof ((import "std/proof")))
  (def {:native native} ((import "./form.md")))
  (def {:ownership ownership :fiber-held fiber-held :refusals refusals} ((import "./datalog.md")))
  (def {:function function :make-block make-block :points points} ((import "./points.md")))
  (def {:facts-of facts-of} ((import "./facts.md")))
  (def {:live-all live-all :released-all released-all :gone-of gone-of}
    ((import "./capture.md")))
  (def {:crossing crossing :cross-refusals cross-refusals} ((import "./crossing.md")))
  (def {:returning returning} ((import "./return.md")))
  (def {:after-calls after-calls :lent lent} ((import "./borrows.md")))
  (def {:replaced replaced} ((import "./replace.md")))
  (def {:made-again made-again} ((import "./again.md")))
  (def {:two-states two-states} ((import "./release.md")))
  (def {:itself-from itself-from} ((import "./states.md")))
  (def {:outlived-from outlived-from} ((import "./closure.md")))
  (def {:classed classed} ((import "./borrowing.md")))
  (def {:in-view in-view} ((import "./view.md")))
  (def {:removing-from removing-from} ((import "./removing.md")))

  (def verdicts [:refused :twice :foreign :stale :early :late :unit :again :join :outlives :crossing
                 :borrowing :removing])

  (defn outs [fun facts]
    "FACTS with each [:out p] named by the :out register of FUN's step at p."
    (def nodes (get (points fun) :nodes))
    ; remove(o, c, p) :- remove([:out p], c, p), out(o, p).
    (put facts :remove (map (fn [[v c p]] [(if (= v [:out p]) (get (get (get nodes p) :node) :out) v) c p])
                            (get facts :remove []))))

  (defn read-facts [fun facts sigs]
    "The FACTS of FUN after the rules the spec reads before the crossing pass, under SIGS."
    (outs fun (replaced (returning ((after-calls sigs) facts)))))

  (defn frees-of [facts]
    "frees(v, q) as a set of [v q], under the Prompt release rule."
    (def released-at (get facts :release []))
    (def steps (set ...(map (fn [[v q]] q) released-at)))
    ; next(q, r) as [r q], where q is a release step or an edge point.
    (def past (proof:relation (map (fn [[q r]] [r q])
                                   (filter (fn [[q r]] (or (contains? steps q)
                                                           (and (array? q) (= (get q 0) :edge))))
                                           (get facts :next)))))
    (def it (proof:iteration))
    (def frees (proof:variable it "frees"))   ; [q v]
    ; frees(v, q) :- release(v, q).
    (proof:extend frees (map (fn [[v q]] [q v]) released-at))
    (while (proof:changed? it)
      ; frees(v, q) :- release(w, q), next(q, r), frees(v, r).
      ; frees(v, e) :- edge(e), next(e, r), frees(v, r).
      (proof:from-join frees frees past (fn [r v q] [q v])))
    (set ...(map (fn [[q v]] [v q]) (proof:elements (proof:complete frees)))))

  (defn checks [fun facts sigs]
    "The verdicts of each check for the FACTS of the function FUN, under SIGS."
    (def uncrossed (classed (read-facts fun facts sigs) sigs))
    (def all (crossing uncrossed (lent sigs)))
    (def owned (ownership all))
    (def release (get facts :release []))
    ; release(v, p), next(p, q), as [v p q]
    (def after (proof:elements (proof:join (proof:relation (map (fn [[v p]] [p v]) release))
                                           (proof:relation (get facts :next))
                                           (fn [p v q] [v p q]))))
    ; ended(v, q): gone, read from the releases AFTER.
    (def ended (set ...(gone-of all owned after)))
    (def fiber (set ...(proof:elements (fiber-held owned))))
    (def live-r (live-all all (lent sigs)))
    (def live (set ...(proof:elements live-r)))
    (def frees (frees-of facts))
    ; twice(v, p) :- release(v, p), ended(v, p).
    {:twice   (filter (fn [vp] (contains? ended vp)) release)
     ; foreign(v, p) :- release(v, p), not owned(v, :fiber, p).
     :foreign (filter (fn [vp] (not (contains? fiber vp))) release)
     ; stale(v, p) :- use(v, p), ended(v, p).
     :stale   (filter (fn [vp] (contains? ended vp)) (get all :use []))
     ; early(v, p) :- release(v, p), next(p, q), live(v, q).
     :early   (map (fn [[v p q]] [v p]) (filter (fn [[v p q]] (contains? live [v q])) after))
     ; late(v, p, q) :- released(v, p, q), not frees(v, q).
     :late    (filter (fn [[v p q]] (not (contains? frees [v q]))) (released-all all (lent sigs)))
     ; The ownership refusals, each the spec's own.
     :unit     (refusals all owned)
     :again    (made-again all owned live-r)
     :join     (distinct (concat (two-states all owned live-r) (itself-from all owned live-r)))
     :outlives (outlived-from all owned live-r)
     :crossing (cross-refusals uncrossed (lent sigs))
     :borrowing (in-view all sigs)
     :removing (removing-from all sigs owned live-r)})

  (defn verify [unit sigs]
    "One struct per function of UNIT: its :id, :name, :refused and each check's verdicts,
     under the callees' claimed signatures SIGS."
    (def all (facts-of unit))
    (->array (map (fn [i]
                    (def f (get all i))
                    (merge {:id (get f :id) :name (get f :name) :refused (get f :refused)}
                           (checks (get unit i) (get f :facts) sigs)))
                  (range (length unit)))))

  (defn judges [unit sigs]
    "A check that UNIT's functions draw its WANTS under SIGS, one struct per function, each
     verdict a want names holding its tuples in any order, and every other none."
    (fn [wants]
      (def answers (verify unit sigs))
      (and (= (length wants) (length answers))
           (all? (fn [i]
                   (all? (fn [k] (= (sort (get (get wants i) k []))
                                    (sort (get (get answers i) k))))
                         verdicts))
                 (range (length wants))))))

  (defn step [kind dst & fields]
    "An instruction of KIND that writes the register DST, with FIELDS."
    (merge {:kind kind :dst dst} (struct ...fields)))

  (defn release [v] "A Release of the value in V." {:kind :release :value v})
  (defn ret [v] "A Return of the value in V." {:kind :return :value v})
  (defn made [d] "A MakeArrayMut of no elements into D." (step :make-array-mut d :elements []))

  (defn alone [instrs term]
    "A unit of one function, of one block of INSTRS ended by TERM."
    [(function [(make-block 0 instrs term)])])

  (def fiber-new (get (native "fiber/new") :fn))
  (defn spawn [instrs]
    "The list x in 1 of the nil in 0, the closure k in 2 over x, fiber/new in 3 storing k into
     the fiber value f in 4 with the mask in 0, then INSTRS."
    (concat [(step :const 0 :value nil) (step :list 1 :head 0 :tail 0)
             (step :make-closure 2 :closure-id 1 :captures [1])
             (step :value-const 3 :value fiber-new) (step :call 4 :func 3 :args [2 0])]
            instrs))

  {:verify verify :judges judges :alone alone :step step :release release :ret ret :made made
   :spawn spawn :fences []})
```

## Not written yet

- The Sink and Owner not passed rules, and an instance's sunk parameters and
  owners. They wait until [the data form](form.md) names the instance a call
  calls. A sink the verifier derives at a call is sound only where the call
  names the sunk instance.
- The instance of a function polymorphic in a parameter, which reads the
  claimed signature of the function a call site passes there
  ([indirect](indirect.md)). It waits for the same naming.
- The check of a function against its own claimed signature, and the One
  place target of [place](place.md) with it.
