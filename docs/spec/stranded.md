# Nothing stranded, in Datalog

<!-- audited: 2026-12-01 -->

How a function that returns while the fiber holds a live value its result does not carry is refused, as Datalog that runs on proof.

[Signatures](signature.md) state the Nothing stranded rule in words.
[Datalog](datalog.md) holds `owned` and `dies`, [liveness](liveness.md)
`live`, and [return](return.md) the use the Return rule gives at each exit.

| Derived | Holds when |
|---------|------------|
| `stranded(v, q)` | at the exit `q`, the fiber holds `v`, which is live, and is neither the returned value nor a container the returned value dies with |

## The rules

| Rule | Datalog |
|------|---------|
| Nothing stranded | `stranded(v, q) :- return(r, p), next(p, q), owned(v, :fiber, q), live(v, q), v ≠ r, not dies(r, v, q).` |

A value live at an exit is one the result needs: the Return rule uses the
result there, and each wait keeps live what the result borrows. The caller's
fiber comes to hold the result, and every value the result dies with. Any
other value the function's fiber holds has no owner after the return, so no
release can follow the result's last use, and the function is refused. The
rule reads `owned`, `live` and `dies` alone, all derived from the function's
facts.

In `part`, `x` is read out of `a`, and the pair `r` borrows `x`, so `a` is
live at the exit and `r` does not die with it. In `held`, the closure `k`
borrows `x`, which is read out of `m`, so `m` waits for `k`. In `bag`, `a`
borrows `x` out of the parameter, so it is a borrowing container, and it
borrows `y` too, which stays the fiber's.

`inner` of [return](return.md) returns a value read out of `a`, which dies
with `a`, so nothing is stranded. In `closed`, the late capture moves `x` into
`k`. In `dead`, `a` is not live at the exit.

```lisp
(fn []
  (def proof ((import "std/proof")))
  (def {:fence fence :fence-from fence-from} ((import "../spec.md")))
  (def {:ownership ownership :units units :steps steps} ((import "./datalog.md")))
  (def {:with-captures with-captures :live-all live-all} ((import "./capture.md")))
  (def return ((import "./return.md")))
  (def {:returning returning} return)
  (def {:classed classed} ((import "./borrowing.md")))

  (defn stranded-from [facts owned live-r]
    "stranded(v, q) as [v q], under the Nothing stranded rule, from FACTS with the Return rule's
     use at each exit, the OWNED that ownership returns and the relation LIVE-R of live."
    (def held (map (fn [[p [v o]]] [v p]) (filter (fn [[p [v o]]] (= o :fiber)) owned)))
    (def live (set ...(proof:elements live-r)))
    (def dies (set ...(map (fn [[[v p] c]] [v p c]) (units owned))))
    ; return(r, p), next(p, q), as [r q]
    (def exits (proof:elements (proof:join (proof:relation (map (fn [[r p]] [p r]) (get facts :return [])))
                                           (proof:relation (get facts :next)) (fn [p r q] [r q]))))
    ; stranded(v, q) :- return(r, p), next(p, q), owned(v, :fiber, q), live(v, q), v ≠ r,
    ;                   not dies(r, v, q).
    (distinct (mapcat (fn [[r q]]
                        (filter (fn [[v p]] (and (= p q) (contains? live [v q]) (not= v r)
                                                 (not (contains? dies [r q v]))))
                                held))
                      exits)))

  (defn strands [facts]
    "The values FACTS strand at an exit, once the Return rule's uses and the late captures are in."
    (def all (with-captures (returning facts)))
    (stranded-from all (ownership all) (live-all all)))

  (def part (fence 'part :doc "A local that a returned pair borrows from is stranded."
    :source "(defn part []
  (def a (list @[1]))         ; 0  a is made
  (pair (first a) ()))        ; 1  x is read out of a   2  r is made, with x as an operand
                              ; 3  r is returned   4  the exit"
    :facts {:next      (steps 4)
            :alloc     [[:a 0] [:r 2]]
            :read      [[:x :a 1]]
            :operand   [[:x :r 2]]
            :immutable [:r]
            :use       [[:a 1] [:x 2]]
            :return    [[:r 3]]}
    :check (fn [part] (= [[:a 4]] (strands part)))))

  (def held (fence 'held :doc "A local that a returned closure borrows through its capture is stranded."
    :source "(defn held []
  (def m (list (list 1)))     ; 0  m is made
  (def x (first m))           ; 1  x is read out of m
  (fn [] x))                  ; 2  k is made, and captures x   3  k is returned   4  the exit"
    :facts {:next      (steps 4)
            :alloc     [[:m 0] [:k 2]]
            :read      [[:x :m 1]]
            :capture   [[:x :k 2]]
            :immutable [:m :x]
            :use       [[:m 1]]
            :return    [[:k 3]]}
    :check (fn [held] (= [[:m 4]] (strands held)))))

  (def bag (fence 'bag :doc "A value a returned borrowing container borrows from the fiber is stranded."
    :source "(defn bag [coll]
  (def y @[1])                ; 0  y is made
  (def a @[])                 ; 1  a is made
  (push a (get coll 0))       ; 2  x is read out of coll   3  x is stored into a
  (push a y)                  ; 4  y is stored into a
  a)                          ; 5  a is returned   6  the exit"
    :facts {:next   (steps 6)
            :param  [[:coll 0]]
            :alloc  [[:y 0] [:a 1]]
            :built  [[:y 0] [:a 1]]
            :read   [[:x :coll 2]]
            :store  [[:x :a 3] [:y :a 4]]
            :use    [[:coll 2] [:a 3] [:x 3] [:a 4] [:y 4]]
            :return [[:a 5]]}
    :check (fn [bag] (= [[:y 6]] (strands (classed bag {}))))))

  (def inner (fence-from return 'inner :doc "A returned value read out of a local dies with it, and strands nothing."
    :check (fn [inner] (empty? (strands inner)))))

  (def closed (fence 'closed :doc "A late capture moves the value into the returned closure."
    :source "(defn closed []
  (def x (list 1 2))          ; 0  x is made
  (fn [] x))                  ; 1  k is made, and captures x   2  k is returned   3  the exit"
    :facts {:next      (steps 3)
            :alloc     [[:x 0] [:k 1]]
            :capture   [[:x :k 1]]
            :immutable [:x]
            :return    [[:k 2]]}
    :check (fn [closed] (empty? (strands closed)))))

  (def dead (fence 'dead :doc "A value that is not live at the exit is not stranded."
    :source "(defn dead []
  (def a @[1])                ; 0  a is made
  (length a)                  ; 1  a is used
  @[2])                       ; 2  r is made   3  r is returned   4  the exit"
    :facts {:next   (steps 4)
            :alloc  [[:a 0] [:r 2]]
            :use    [[:a 1]]
            :return [[:r 3]]}
    :check (fn [dead] (empty? (strands dead)))))

  {:stranded-from stranded-from :fences [part held bag inner closed dead]})
```
