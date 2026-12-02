# Back reference, in Datalog

<!-- audited: 2026-12-01 -->

How a store of a value into a container that dies with it moves nothing and makes a reference, as Datalog that runs on proof.

[The ownership rules](ownership.md) state the Back reference rule in words.
[Datalog](datalog.md) holds the facts, `owned` and `dies`, and
[liveness](liveness.md) holds `reached`.

| Derived | Holds when |
|---------|------------|
| `back(v, c, p)` | the store of `v` into `c` at step `p` is a back store: the fiber holds `v`, and `c` dies with `v` |
| `stored(v, c, p)` | the store of `v` into `c` at step `p` is no back store |

## The rules

| Rule | Datalog |
|------|---------|
| Back reference | `back(v, c, p) :- store(v, c, p), owned(v, :fiber, p), dies(c, v, p).` |
| Back reference | `stored(v, c, p) :- store(v, c, p), not back(v, c, p).` where the Store rule reads `stored` in place of `store` |
| Back reference | `live(v, p) :- back(v, c, s), remove(r, d, p0), dies(c, d, p0), reached(r, p).` |

`back` negates through `owned`, and `owned` reads the stores, so the rule runs
in rounds. Each round derives `owned` from the stores the round before left,
and takes each back store it finds out of them. The stores left fall each
round, so the rounds stop at the first round that finds none
([the principles](principles.md)).

A back store leaves `c` referring to `v` inside the unit. While `c` stays in
the unit, Container waits keeps `v` live through each use of `c`, since `c`
dies with `v`. A removal can take `c` out under a new name: `r`, taken out of
`d`, may be `c` or hold it wherever `c` dies with `d`. So `v` waits while `r`
is reached, and is released no earlier than the death of `c`.

`rooted` answers the facts after the rounds, each back store under `:back`,
and `back` is the wait for liveness. The verifier runs the rounds after the
crossing pass ([the verifier](verifier.md)), and [capture](capture.md) runs
the wait beside every other.

In `knot`, the push at step 2 moves `b` into `a`, so `b` dies with `a`, and
the push at step 3 is a back store. The fiber keeps `a`, which is released
after its use at step 4, and `b` dies with it. Under the Store rule alone, `a`
moves into `b`, no chain of owners reaches the fiber, and nothing is released.

In `later`, `r` is taken out of `a` at step 4, and may be `b`, which refers to
`a`. `x` is read out of `r`, so it may be `a` itself. `a` waits while `r` is
reached, and both are released after the use of `x` at step 6. Without the
wait, `a` is released after the removal.

In `twice`, the push at step 5 moves `a` into `b` while all the stores stand,
so the push at step 6 is no back store in the first round. The second round
reads `a` as the fiber's at step 6, and that push is a back store too. In
`under`, `o` holds `a`, so the push at step 5 stores a value the fiber does not
hold, and the Store inside a unit rule still refuses it.

```lisp
(fn []
  (def proof ((import "std/proof")))
  (def {:fence fence} ((import "../spec.md")))
  (def {:ownership ownership :units units :refusals refusals :steps steps} ((import "./datalog.md")))
  (def {:operand operand} ((import "./liveness.md")))
  (def {:releases releases} ((import "./release.md")))
  (def {:removal removal} ((import "./removal.md")))

  (defn back-stores [facts]
    "back(v, c, p) as [v c p]: each store of FACTS of a value the fiber holds into a container that dies with it."
    (def owned (ownership facts))
    (def held (set ...(map (fn [[p [v o]]] [v p]) (filter (fn [[p [v o]]] (= o :fiber)) owned))))
    (def dies (set ...(map (fn [[[v p] c]] [v p c]) (units owned))))
    (filter (fn [[v c p]] (and (contains? held [v p]) (contains? dies [c p v]))) (get facts :store [])))

  (defn rooted [facts]
    "FACTS after the rounds of the Back reference rule, each back store moved from :store to :back."
    (def @now facts)
    (def @found (back-stores now))
    ; Each round reads the owners the stores left by the round before give; :store falls each round.
    (while (nonempty? found)
      (let [moved (set ...found)]
        (assign now (merge now {:store (freeze (->array (filter (fn [s] (not (contains? moved s)))
                                                                (get now :store []))))
                                :back (freeze (->array (concat (get now :back []) found)))})))
      (assign found (back-stores now)))
    (merge now {:back (get now :back [])}))

  (defn back [facts owned it live live-by live-at reach-by]
    "The clause for live under the Back reference rule, for liveness."
    ; holds(c, r): r, taken out of d at p0, may be c or hold it, where c dies with d at p0.
    (def holds (proof:join (proof:relation (map (fn [[r d p0]] [[d p0] r]) (get facts :remove [])))
                           (proof:relation (map (fn [[[c p] d]] [[d p] c]) (units owned)))
                           (fn [_ r c] [c r])))
    ; [r v]: v waits while r is reached.
    (def waits (proof:join (proof:relation (map (fn [[v c s]] [c v]) (get facts :back []))) holds
                           (fn [c v r] [r v])))
    (fn []
      ; live(v, p) :- back(v, c, s), remove(r, d, p0), dies(c, d, p0), reached(r, p).
      (proof:from-join live reach-by waits (fn [r p v] [p v]))))

  (def knot (fence 'knot :doc "A store into a container that dies with the value moves nothing."
    :source "(defn knot []
  (def a @[])          ; 0  a is made
  (def b @[])          ; 1  b is made
  (push a b)           ; 2  b is stored into a
  (push b a)           ; 3  a is stored into b, a back store
  (length a))          ; 4  a is used
                       ; 5  the exit"
    :facts {:next  (steps 5)
            :alloc [[:a 0] [:b 1]]
            :store [[:b :a 2] [:a :b 3]]
            :use   [[:a 2] [:b 2] [:b 3] [:a 3] [:a 4]]}
    :check (fn [facts]
             (def knot (rooted facts))
             (and (= [[:a :b 3]] (get knot :back))
                  (= [[:a 4 5]] (releases knot (ownership knot) removal operand back))))))

  (def later (fence 'later :doc "A value waits while a removal that may hold its back container is reached."
    :source "(defn later []
  (def a @[])          ; 0  a is made
  (def b @[])          ; 1  b is made
  (push a b)           ; 2  b is stored into a
  (push b a)           ; 3  a is stored into b, a back store
  (def r (pop a))      ; 4  r is taken out of a
  (def x (get r 0))    ; 5  x is read out of r
  (length x))          ; 6  x is used
                       ; 7  the exit"
    :facts {:next   (steps 7)
            :alloc  [[:a 0] [:b 1]]
            :store  [[:b :a 2] [:a :b 3]]
            :remove [[:r :a 4]]
            :read   [[:x :r 5]]
            :use    [[:a 2] [:b 2] [:b 3] [:a 3] [:a 4] [:r 5] [:x 6]]}
    :check (fn [facts]
             (def later (rooted facts))
             (= |[:a 6 7] [:r 6 7]| (set ...(releases later (ownership later) removal operand back))))))

  (def twice (fence 'twice :doc "A store the round before leaves the fiber's is a back store in the next round."
    :source "(defn twice []
  (def a @[])          ; 0  a is made
  (def b @[])          ; 1  b is made
  (def c @[])          ; 2  c is made
  (push a b)           ; 3  b is stored into a
  (push a c)           ; 4  c is stored into a
  (push b a)           ; 5  a is stored into b, a back store
  (push c a)           ; 6  a is stored into c, a back store in the second round
  (length a))          ; 7  a is used
                       ; 8  the exit"
    :facts {:next  (steps 8)
            :alloc [[:a 0] [:b 1] [:c 2]]
            :store [[:b :a 3] [:c :a 4] [:a :b 5] [:a :c 6]]
            :use   [[:a 3] [:b 3] [:a 4] [:c 4] [:b 5] [:a 5] [:c 6] [:a 6] [:a 7]]}
    :check (fn [facts]
             (def twice (rooted facts))
             (and (= [[:a :b 5] [:a :c 6]] (get twice :back))
                  (= [[:a 7 8]] (releases twice (ownership twice) removal operand back))))))

  (def under (fence 'under :doc "A store of a value a container holds is no back store, and stays refused."
    :source "(defn under []
  (def o @[])          ; 0  o is made
  (def a @[])          ; 1  a is made
  (push o a)           ; 2  a is stored into o
  (def b @[])          ; 3  b is made
  (push a b)           ; 4  b is stored into a
  (push b a)           ; 5  a is stored into b, which o holds: refused
  (length o))          ; 6  o is used
                       ; 7  the exit"
    :facts {:next  (steps 7)
            :alloc [[:o 0] [:a 1] [:b 3]]
            :store [[:a :o 2] [:b :a 4] [:a :b 5]]
            :use   [[:o 2] [:a 2] [:a 4] [:b 4] [:b 5] [:a 5] [:o 6]]}
    :check (fn [facts]
             (def under (rooted facts))
             (and (empty? (get under :back)) (= [[:a :b 5]] (refusals under (ownership under)))))))

  {:rooted rooted :back back :fences [knot later twice under]})
```
