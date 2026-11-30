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

In `clean`, each arm releases what it no longer uses on entry or after its
last use, and the `then` arm releases two values in one run. In `edge`, the
Branch hands `b` to each arm's parameter, and the `else` edge enters a block
that takes one, so the release of `a` lies at that block's first step.

`twice` releases `a` again, and `foreign` releases `x` after the push moved it
into `c`. `stale` releases `a` before its use, so the use is stale, the release
is early, and no release lies after the use. In `early`, the closure `k`
borrows the immutable `a`, so `a` waits for `k`. `late` releases `a` one step
past the edge. In `inner`, `e` is read out of `c`, so its region ends with the
release of `c`. In `removed`, `x` may be the `r` that the pop takes out of `c`,
so its region ends with the release of `r`, and `r` waits for `x`. A count
instruction stays refused in `counted`. In `claimed`,
the callee's claim that its result is fresh makes the fiber hold `r`, and
without the claim the release of `r` is not the fiber's:

```lisp
(fn []
  (def {:fence fence} ((import "../spec.md")))
  (def {:function function :make-block make-block} ((import "./points.md")))
  (def {:facts-of facts-of} ((import "./facts.md")))

  (def verdicts [:refused :twice :foreign :stale :early :late])

  (defn verify [unit sigs]
    "One struct per function of UNIT: its :id, :name, :refused and each check's verdicts,
     under the callees' claimed signatures SIGS."
    (->array (map (fn [f] (merge {:id (get f :id) :name (get f :name)}
                                 (from-pairs (map (fn [k] [k []]) verdicts))))
                  (facts-of unit))))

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

  ; a in 0: used at 1, released at 2 and again at 3.
  (def twice (fence 'twice :doc "A second release of a value is refused."
    :facts [{:twice [[0 3]]}]
    :check (judges [(function [(make-block 0 [(made 0) (step :length 1 :src 0) (release 0) (release 0)]
                                           (ret 1))])]
                   {})))

  ; c in 0, x in 1; the push at 2 moves x into c, x is released at 3, c used at 4.
  (def foreign (fence 'foreign :doc "A release of a value moved into a container is refused."
    :facts [{:foreign [[1 3]]}]
    :check (judges [(function [(make-block 0 [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1)
                                              (release 1) (step :length 3 :src 0) (release 0)]
                                           (ret 3))])]
                   {})))

  ; a in 0: released at 1, used at 2.
  (def stale (fence 'stale :doc "A use after its value's release is stale, its release early."
    :facts [{:stale [[0 2]] :early [[0 1]] :late [[0 2 3]]}]
    :check (judges [(function [(make-block 0 [(made 0) (release 0) (step :length 1 :src 0)] (ret 1))])]
                   {})))

  ; a in 1, immutable; k in 2 captures a; a released at 3; k called at 4 and released at 5.
  (def early (fence 'early :doc "A release while a closure borrows the value is early."
    :facts [{:early [[1 3]] :late [[1 4 5]]}]
    :check (judges [(function [(make-block 0 [(step :const 0 :value nil) (step :list 1 :head 0 :tail 0)
                                              (step :make-closure 2 :closure-id 1 :captures [1])
                                              (release 1) (step :call 3 :func 2 :args []) (release 2)]
                                           (ret 3))])]
                   {})))

  ; a in 0: used at 1, released at 3, past the Const at 2.
  (def late (fence 'late :doc "A release past the spec's edge is late."
    :facts [{:late [[0 1 2]]}]
    :check (judges [(function [(make-block 0 [(made 0) (step :length 1 :src 0) (step :const 2 :value nil)
                                              (release 0)]
                                           (ret 1))])]
                   {})))

  ; c in 0, x in 1, pushed into c at 2; e in 3 is read out of c; c released at 4, e used at 5.
  (def inner (fence 'inner :doc "A use of a value read out of a released container is stale."
    :facts [{:stale [[3 5]] :early [[0 4]] :late [[0 5 6]]}]
    :check (judges [(function [(make-block 0 [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1)
                                              (step :array-mut-ref-or-nil 3 :src 0) (release 0)
                                              (step :length 4 :src 3)]
                                           (ret 4))])]
                   {})))

  ; c in 0, y in 1 pushed at 2; x in 3 read out of c; r in 4 popped from c and released at 5;
  ; x used at 6, c at 7.
  (def removed (fence 'removed :doc "A use of a value that may be a released removal is stale."
    :facts [{:stale [[3 6]] :early [[4 5]] :late [[4 6 7]]}]
    :check (judges [(function [(make-block 0 [(made 0) (made 1) (step :array-mut-push 2 :array 0 :value 1)
                                              (step :array-mut-ref-or-nil 3 :src 0) (step :pop 4 :src 0)
                                              (release 4) (step :length 5 :src 3)
                                              (step :length 6 :src 0) (release 0)]
                                           (ret 5))])]
                   {})))

  (def counted (fence 'counted :doc "A count instruction stays refused."
    :facts [{:refused [[:decref-region 3]]}]
    :check (judges [(function [(make-block 0 [(made 0) (step :length 1 :src 0) (release 0)
                                              {:kind :decref-region :region-id 0}]
                                           (ret 1))])]
                   {})))

  ; k in 0 is called at 1 into r in 1; k released at 2; r used at 3 and released at 4.
  (def claimed-unit
    [(function [(make-block 0 [(step :make-closure 0 :closure-id 1 :captures [])
                               (step :call 1 :func 0 :args []) (release 0)
                               (step :length 2 :src 1) (release 1)]
                            (ret 2))])])
  (def claimed (fence 'claimed :doc "A callee claimed fresh gives the fiber its result."
    :facts [[{}] [{:foreign [[1 4]]}]]
    :check (fn [[with without]]
             (and ((judges claimed-unit {:fresh [[:closure 1]]}) with)
                  ((judges claimed-unit {}) without)))))

  {:verify verify
   :fences [clean edge twice foreign stale early late inner removed counted claimed]})
```

## Not written yet

- The Sink and Owner not passed rules, and an instance's sunk parameters and
  owners. They wait until [the data form](form.md) names the instance a call
  calls. A sink the verifier derives at a call is sound only where the call
  names the sunk instance.
- The Payload and Resume replaces rules.
- The check of a function against its own claimed signature.
- The refusals of [the ownership rules](ownership.md) over a function's facts.
