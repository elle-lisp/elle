# The verifier's checks, in Datalog

<!-- audited: 2026-11-30 -->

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
| 3 | the Payload and Resume replaces rules | [payload](payload.md), [replace](replace.md) |
| 4 | the Crossing a fiber pass, after the first pass of captures | [crossing](crossing.md) |
| 5 | every wait, and the Fresh result that borrows wait | [capture](capture.md) |

Each claimed signature names its callee as [the callees](callees.md) do. The
verifier names the old payload that the Payload rule calls `[:out p]` by the
`:out` register `o` of the resume at `p`:
`remove(o, c, p) :- remove([:out p], c, p), out(o, p).`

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

In `clean`, each arm releases what it no longer uses on entry or after its
last use, and the `then` arm releases two values in one run. In `edge`, the
Branch hands `b` to each arm's parameter, and the `else` edge enters a block
that takes one, so the release of `a` lies at that block's first step.

`returned` holds no release of the array it returns, and `crossed` none of the
array its Emit hands to the parent. A count instruction stays refused in
`counted`. [Faults](faults.md) holds a unit for each fault the checks refuse,
and [taken](taken.md) a unit for each value the fiber comes to hold:

```lisp
(fn []
  (def proof ((import "std/proof")))
  (def {:fence fence} ((import "../spec.md")))
  (def {:ownership ownership :fiber-held fiber-held} ((import "./datalog.md")))
  (def {:function function :make-block make-block :points points} ((import "./points.md")))
  (def {:facts-of facts-of} ((import "./facts.md")))
  (def {:live-all live-all :released-all released-all :gone-of gone-of}
    ((import "./capture.md")))
  (def {:crossing crossing} ((import "./crossing.md")))
  (def {:returning returning} ((import "./return.md")))
  (def {:after-calls after-calls :lent lent} ((import "./borrows.md")))
  (def {:replaced replaced} ((import "./replace.md")))

  (def verdicts [:refused :twice :foreign :stale :early :late])

  (defn outs [fun facts]
    "FACTS with each [:out p] named by the :out register of FUN's step at p."
    (def nodes (get (points fun) :nodes))
    ; remove(o, c, p) :- remove([:out p], c, p), out(o, p).
    (put facts :remove (map (fn [[v c p]] [(if (= v [:out p]) (get (get (get nodes p) :node) :out) v) c p])
                            (get facts :remove []))))

  (defn judged-facts [fun facts sigs]
    "The FACTS of FUN after the rules the spec reads, in their order, under SIGS."
    (crossing (outs fun (replaced (returning ((after-calls sigs) facts)))) (lent sigs)))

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
    (def all (judged-facts fun facts sigs))
    (def owned (ownership all))
    (def release (get facts :release []))
    ; release(v, p), next(p, q), as [v p q]
    (def after (proof:elements (proof:join (proof:relation (map (fn [[v p]] [p v]) release))
                                           (proof:relation (get facts :next))
                                           (fn [p v q] [v p q]))))
    ; ended(v, q): gone, read from the releases AFTER.
    (def ended (set ...(gone-of all owned after)))
    (def fiber (set ...(proof:elements (fiber-held owned))))
    (def live (set ...(proof:elements (live-all all (lent sigs)))))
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
     :late    (filter (fn [[v p q]] (not (contains? frees [v q]))) (released-all all (lent sigs)))})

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

  ; a in 1, b in 2; then: both used at 4, released at 5 and 6; else: a at 8, b used at 9.
  (def clean (fence 'clean :doc "Each release lies on the spec's edge, two in one run."
    :facts [{}]
    :check (judges [(function [(make-block 0 [(step :param 0 :index 0) (made 1) (made 2)]
                                           {:kind :branch :cond 0 :then-label 1 :else-label 2})
                               (make-block 1 [(step :identical 3 :lhs 1 :rhs 2) (release 1) (release 2)]
                                           (ret 3))
                               (make-block 2 [(release 1) (step :length 4 :src 2) (release 2)]
                                           (ret 4))] :params 1)]
                   {})))

  ; a in 1 and b in 2; the Branch at 3 hands b to 5 and to 6; the else block starts at 9.
  (def edge (fence 'edge :doc "A release on an edge point lies at the first step of its block."
    :facts [{}]
    :check (judges [(function [(make-block 0 [(step :param 0 :index 0) (made 1) (made 2)]
                                           {:kind :branch :cond 0 :then-label 1 :then-args [2]
                                            :else-label 2 :else-args [2]})
                               (make-block 1 [(step :length 7 :src 1) (release 1)
                                              (step :length 8 :src 5) (release 5)]
                                           (ret 8) :params [5])
                               (make-block 2 [(release 1) (step :length 9 :src 6) (release 6)]
                                           (ret 9) :params [6])] :params 1)]
                   {})))

  ; a in 0: used at 1 and returned at 2.
  (def returned (fence 'returned :doc "A returned value has no release."
    :facts [{}]
    :check (judges (alone [(made 0) (step :length 1 :src 0)] (ret 0)) {})))

  ; a in 0 crosses at the Emit at 1; the resume value in 5 is released at 2.
  (def crossed (fence 'crossed :doc "A value an Emit hands to the parent has no release."
    :facts [{}]
    :check (judges [(function [(make-block 0 [(made 0)]
                                           {:kind :emit :signal |:yield| :value 0 :resume-label 1})
                               (make-block 1 [(release 5) (step :const 6 :value nil)] (ret 6)
                                           :params [5])])]
                   {})))

  (def counted (fence 'counted :doc "A count instruction stays refused."
    :facts [{:refused [[:decref-region 3]]}]
    :check (judges (alone [(made 0) (step :length 1 :src 0) (release 0)
                           {:kind :decref-region :region-id 0}]
                          (ret 1))
                   {})))

  {:verify verify :judges judges :alone alone :step step :release release :ret ret :made made
   :fences [clean edge returned crossed counted]})
```

## Not written yet

- The Sink and Owner not passed rules, and an instance's sunk parameters and
  owners. They wait until [the data form](form.md) names the instance a call
  calls. A sink the verifier derives at a call is sound only where the call
  names the sunk instance.
- A function that makes a fiber: `fiber/new` declares no signature, so
  [refused](refused.md) refuses its call.
- The check of a function against its own claimed signature.
- The refusals of [the ownership rules](ownership.md) over a function's facts.
