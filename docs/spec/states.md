# A value in two states, in Datalog

<!-- audited: 2026-12-01 -->

How a value fresh on one path and a parameter or free name itself on another is refused after the join, as Datalog on proof.

[Release](release.md) holds the Join clause for a value with an owner fact, and
[the ownership rules](ownership.md) state the Join rule in words.

| Derived | Holds when |
|---------|------------|
| `start(p)` | no step leads to step `p` |
| `same(v, x, p)` | at the start of step `p`, a path reaches `p` on which `v` is the parameter or free name `x` itself |

## The rules

| Rule | Datalog |
|------|---------|
| Join | `start(p) :- next(p, q), not next(o, p).` |
| Join | `same(x, x, p) :- param(x, i), start(p).` and `same(n, n, p) :- free(n), start(p).` |
| Join | `same(v, z, q) :- same(v, z, p), next(p, q), not defined(v, p).` where `defined` is `alloc`, `read`, `remove` or `pass` |
| Join | `same(x, z, q) :- pass(y, x, p), same(y, z, p), next(p, q).` |
| Join | `refused(v, p) :- owned(v, :fiber, p), same(v, x, p), live(v, p).` |

A value fresh on one path and a parameter or free name itself on another is in
two states. A parameter carries no owner fact, so the Join clause of
[release](release.md) misses it, and the Join clause here reads `same` instead.
`same` follows the paths as `owned` does, so a step that defines `v` again ends
what `v` was before. A function where every step follows another has no start,
and it stops the clause.

[Split](split.md) runs the steps after the join once per state, and on a path
where the value is a parameter or free name itself, its state holds no owner. A
copy per state does not reach a result, whose code after the join lies in the
caller. So the refusal of a result is part of the Join target
([the judgment](judgment.md)).

In `fresh-or`, `r` is a new array on one path and `a` on the other. `either`,
`fill` and `id` of [return](return.md) each return a result in one state. In
`ra`, `r` is `a` until step 3 hands it a new array, so the use at step 4 meets
one state. In `rp`, the parameter `a` itself is made again at step 2, and in
`ring` no step is a start:

```lisp
(fn []
  (def proof ((import "std/proof")))
  (def {:fence fence :fence-from fence-from} ((import "../spec.md")))
  (def {:ownership ownership :fiber-held fiber-held :steps steps} ((import "./datalog.md")))
  (def {:liveness liveness} ((import "./liveness.md")))
  (def return ((import "./return.md")))
  (def {:returning returning} return)

  (defn same-of [facts]
    "same(v, x, p) as a relation of [[v p] x], under the Join rule."
    (def [next pass] (map (fn [k] (get facts k [])) [:next :pass]))
    ; start(p) :- next(p, q), not next(o, p).
    (def targets (set ...(map (fn [[p q]] q) next)))
    (def starts (distinct (filter (fn [p] (not (contains? targets p))) (map first next))))
    (def names (concat (map first (get facts :param [])) (get facts :free [])))
    (assert (or (empty? names) (nonempty? starts)) "a function with no start stops the Join clause")
    ; defined(v, p), where defined is alloc, read, remove or pass.
    (def defined (proof:relation (concat (get facts :alloc [])
                                         (map (fn [[v c p]] [v p]) (concat (get facts :read [])
                                                                           (get facts :remove [])))
                                         (map (fn [[y x p]] [x p]) pass))))
    (def next-r (proof:relation next))
    (def handed (proof:relation (map (fn [[y x p]] [[y p] x]) pass)))
    (def it (proof:iteration))
    (def same (proof:variable it "same"))       ; [[v p] z]
    (def by-step (proof:variable it "by-step")) ; [p [v z]]
    (def kept (proof:variable it "kept"))       ; [[v p] [z q]]
    (def passed (proof:variable it "passed"))   ; [p [x z]]
    ; same(x, x, p) :- param(x, i), start(p).  same(n, n, p) :- free(n), start(p).
    (proof:extend same (mapcat (fn [n] (map (fn [p] [[n p] n]) starts)) names))
    (while (proof:changed? it)
      ; same(v, z, q) :- same(v, z, p), next(p, q), not defined(v, p).
      (proof:from-map by-step same (fn [[[v p] z]] [p [v z]]))
      (proof:from-join kept by-step next-r (fn [p [v z] q] [[v p] [z q]]))
      (proof:from-antijoin same kept defined (fn [[v p] [z q]] [[v q] z]))
      ; same(x, z, q) :- pass(y, x, p), same(y, z, p), next(p, q).
      (proof:from-join passed same handed (fn [[y p] z x] [p [x z]]))
      (proof:from-join same passed next-r (fn [p [x z] q] [[x q] z])))
    (proof:complete same))

  (defn itself-from [facts owned live-r]
    "refused(v, p) as [v p], under the Join rule, where v is a parameter or free name itself,
     from the OWNED that ownership returns and the relation LIVE-R that liveness returns."
    ; refused(v, p) :- owned(v, :fiber, p), same(v, x, p), live(v, p).
    (def fiber (proof:map (fiber-held owned) (fn [vp] [vp true])))
    (def named (proof:join fiber (same-of facts) (fn [vp _ x] [vp true])))
    (proof:elements (proof:join named (proof:map live-r (fn [vp] [vp true])) (fn [vp _ _] vp))))

  (defn itself-refusals [facts]
    "refused(v, p) as [v p], under the Join rule, where v is a parameter or free name itself."
    (def owned (ownership facts))
    (itself-from facts owned (liveness facts owned)))

  (defn one-state [name]
    "The fence NAME of return, built here: its result is in one state."
    (fence-from return name :doc (string "The result of " name " is in one state.")
                :check (fn [f] (empty? (itself-refusals (returning f))))))

  (def fresh-or (fence 'fresh-or
    :doc "r is fresh or a itself after the join, and is not refused where it is dead there."
    :source "(defn fresh-or [a c]
  (if c                       ; 0  the test
    (array)                   ; 1  v is made   2  v is handed to r
    a))                       ; 3  a is handed to r
                              ; 4  r is returned   5  the exit"
    :facts {:next   [[0 1] [1 2] [2 4] [0 3] [3 4] [4 5]]
            :param  [[:a 0]]
            :alloc  [[:v 1]]
            :pass   [[:v :r 2] [:a :r 3]]
            :return [[:r 4]]}
    :check (fn [fresh-or] (and (= [[:r 4] [:r 5]] (itself-refusals (returning fresh-or)))
                               (empty? (itself-refusals (put fresh-or :return [])))))))

  (def ra (fence 'ra
    :doc "r is a until a new array is handed to it, so its later use meets one state."
    :source "(defn ra [a]
  (def @r a)                  ; 0  a is handed to r
  (length r)                  ; 1  r is used
  (assign r (array 1))        ; 2  v is made   3  v is handed to r
  (length r))                 ; 4  r is used
                              ; 5  the exit"
    :facts {:next  (steps 5)
            :param [[:a 0]]
            :alloc [[:v 2]]
            :pass  [[:a :r 0] [:v :r 3]]
            :use   [[:r 1] [:r 4]]}
    :check (fn [ra] (empty? (itself-refusals ra)))))

  (def rp (fence 'rp
    :doc "a is the parameter until a new array is handed to it, so its later use meets one state."
    :source "(defn rp [@a]
  (length a)                  ; 0  a is used
  (assign a (array 1))        ; 1  v is made   2  v is handed to a
  (length a))                 ; 3  a is used
                              ; 4  the exit"
    :facts {:next  (steps 4)
            :param [[:a 0]]
            :alloc [[:v 1]]
            :pass  [[:v :a 2]]
            :use   [[:a 0] [:a 3]]}
    :check (fn [rp] (empty? (itself-refusals rp)))))

  (def ring (fence 'ring :doc "A function where every step follows another stops the clause."
    :facts {:next [[0 1] [1 0]] :param [[:a 0]] :use [[:a 1]]}
    :check (fn [ring] (not (get (protect (itself-refusals ring)) 0)))))

  {:same-of same-of :itself-from itself-from :itself-refusals itself-refusals
   :fences [fresh-or ra rp ring ...(map one-state ['either 'fill 'id])]})
```
