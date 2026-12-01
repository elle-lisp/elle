# Borrowing in view, in Datalog

<!-- audited: 2026-11-30 -->

Where a borrowing container may go and keep its class, as Datalog that runs on proof.

[The ownership rules](ownership.md) state the Borrowing in view rule in words,
[borrowing](borrowing.md) makes a container borrowing, and
[owning](owning.md) says which parameter a callee reads as owning.

| Derived | Holds when |
|---------|------------|
| `refused(c, p)` | step `p` takes the borrowing container `c` where its class is lost |

## The rules

| Rule | Datalog |
|------|---------|
| Borrowing in view | `refused(c, p) :- store(c, z, p), borrowing(c).` and the same for `borrow(c, z, p)`, `operand(c, v, p)` and `capture(c, k, p)` |
| Borrowing in view | `refused(c, p) :- call(r, f, p), arg(c, i, p), borrowing(c), owning(f, i).` |
| Borrowing in view | `refused(c, p) :- call(r, f, p), arg(c, i, p), borrowing(c), returned(f, i), not itself(f, i), not fresh(f).` |
| Borrowing in view | `refused(y, p) :- pass(y, x, p), borrowing(y), pass(z, x, q), not borrowing(z), not immediate(z).` |
| Borrowing in view | `refused(v, p) :- return(v, p), borrowing(v), return(w, q), not borrowing(w), not immediate(w).` |

A removal takes ownership only out of an owning container, so a step that
removes needs the container's class, and the Borrowing in view rule keeps the
class where a rule reads it. A borrowing container is never stored, made an
operand or captured, so each container read out of another, or reached through
a capture, is owning. A call loses the class where its callee reads the
parameter as owning or may return it under another name ([owning](owning.md)).
A value that is a borrowing container on one path and another heap value on
another has no one class, under One state per name
([the principles](principles.md)).

In `sv`, the store of the borrowing `a` into `w` is refused. In `bb`, `w` is
borrowing too, so it borrows `a`, and that borrow is refused. The list `v` in
`ob` takes `a` as an operand, and the closure `k` in `cb` captures `a`, so
each is refused.

In `mix`, `r` is `a` on one path and the fresh `b` on the other, so the pass
of `a` is refused, and with nil in place of `b` it is not. `rx` returns `a` at
one exit and `b` at the other, so the return of `a` is refused:

```lisp
(fn []
  (def {:fence fence} ((import "../spec.md")))
  (def {:steps steps} ((import "./datalog.md")))
  (def {:classed classed} ((import "./borrowing.md")))

  (defn in-view [facts sigs]
    "refused(c, p) as [c p], under the Borrowing in view rule, from the FACTS classed answers and
     the callees' SIGS."
    (def borrowing (set ...(get facts :borrowing [])))
    (def immediate (set ...(get facts :immediate [])))
    (defn other? [v] (not (or (contains? borrowing v) (contains? immediate v))))
    (def [owning returned itself fresh] (map (fn [k] (set ...(get sigs k []))) [:owning :returned :itself :fresh]))
    (def callee (from-pairs (map (fn [[r f p]] [p f]) (get facts :call []))))
    (defn mine [k] (filter (fn [t] (contains? borrowing (first t))) (get facts k [])))
    ; refused(c, p) :- store(c, z, p), borrowing(c).  The same for borrow, operand and capture.
    (def held (mapcat mine [:store :borrow :operand :capture]))
    ; refused(c, p) :- call(r, f, p), arg(c, i, p), borrowing(c), owning(f, i).
    ; refused(c, p) :- call(r, f, p), arg(c, i, p), borrowing(c), returned(f, i), not itself(f, i),
    ;                  not fresh(f).
    (def lost (filter (fn [[c i p]]
                        (def f (get callee p))
                        (or (contains? owning [f i])
                            (and (contains? returned [f i]) (not (contains? itself [f i]))
                                 (not (contains? fresh f)))))
                      (mine :arg)))
    ; refused(y, p) :- pass(y, x, p), borrowing(y), pass(z, x, q), not borrowing(z), not immediate(z).
    (def passes (get facts :pass []))
    (def mixed (filter (fn [[y x p]] (any? (fn [[z w q]] (and (= w x) (other? z))) passes)) (mine :pass)))
    ; refused(v, p) :- return(v, p), borrowing(v), return(w, q), not borrowing(w), not immediate(w).
    (def two (filter (fn [_] (any? (fn [[w q]] (other? w)) (get facts :return []))) (mine :return)))
    (distinct (concat (map (fn [t] [(first t) (last t)]) (concat held lost mixed)) two)))

  (defn refused-of [facts] "The refusals of the Borrowing in view rule in FACTS, once classed."
    (in-view (classed facts {}) {}))

  (def sv (fence 'sv :doc "A store of a borrowing container is refused."
    :source "(defn sv [coll]
  (def a @[])                 ; 0  a is made
  (def x (get coll 0))        ; 1  x is read out of coll
  (push a x)                  ; 2  x is stored into a
  (def w @[])                 ; 3  w is made
  (push w a)                  ; 4  a is stored into w
  (length w))                 ; 5  w is used   6  the exit"
    :facts {:next  (steps 6)
            :param [[:coll 0]]
            :alloc [[:a 0] [:w 3]]
            :built [[:a 0] [:w 3]]
            :read  [[:x :coll 1]]
            :store [[:x :a 2] [:a :w 4]]
            :use   [[:coll 1] [:a 2] [:x 2] [:w 4] [:a 4] [:w 5]]}
    :check (fn [sv] (= [[:a 4]] (refused-of sv)))))

  (def bb (fence 'bb :doc "A borrowing container that borrows another is refused."
    :source "(defn bb [coll]
  (def a @[])                 ; 0  a is made
  (def x (get coll 0))        ; 1  x is read out of coll
  (push a x)                  ; 2  x is stored into a
  (def w @[])                 ; 3  w is made
  (push w x)                  ; 4  x is stored into w
  (push w a)                  ; 5  a is stored into w
  (length w))                 ; 6  w is used   7  the exit"
    :facts {:next  (steps 7)
            :param [[:coll 0]]
            :alloc [[:a 0] [:w 3]]
            :built [[:a 0] [:w 3]]
            :read  [[:x :coll 1]]
            :store [[:x :a 2] [:x :w 4] [:a :w 5]]
            :use   [[:coll 1] [:a 2] [:x 2] [:w 4] [:x 4] [:w 5] [:a 5] [:w 6]]}
    :check (fn [bb] (= [[:a 5]] (refused-of bb)))))

  (defn held-by [kind tuple] "The facts of a unit whose step 3 holds the borrowing a, as the fact KIND gives TUPLE."
    {:next  (steps 5)
     :param [[:coll 0]]
     :alloc [[:a 0] [(get tuple 1) 3]]
     :built [[:a 0]]
     :read  [[:x :coll 1]]
     :store [[:x :a 2]]
     kind   [tuple]
     :use   [[:coll 1] [:a 2] [:x 2] [(get tuple 1) 4]]})

  (def ob (fence 'ob :doc "A borrowing container made an operand is refused."
    :source "(defn ob [coll]
  (def a @[])                 ; 0  a is made
  (def x (get coll 0))        ; 1  x is read out of coll
  (push a x)                  ; 2  x is stored into a
  (def v (list a))            ; 3  v is made, with a as an operand
  (length v))                 ; 4  v is used   5  the exit"
    :facts (put (held-by :operand [:a :v 3]) :immutable [:v])
    :check (fn [ob] (= [[:a 3]] (refused-of ob)))))

  (def cb (fence 'cb :doc "A borrowing container captured is refused."
    :source "(defn cb [coll]
  (def a @[])                 ; 0  a is made
  (def x (get coll 0))        ; 1  x is read out of coll
  (push a x)                  ; 2  x is stored into a
  (def k (fn [] (length a)))  ; 3  k is made, and captures a
  (k))                        ; 4  k is used   5  the exit"
    :facts (held-by :capture [:a :k 3])
    :check (fn [cb] (= [[:a 3]] (refused-of cb)))))

  (def mix (fence 'mix :doc "A borrowing container handed on beside a fresh value is refused, and beside nil it is not."
    :source "(defn mix [coll c]
  (def a @[])                 ; 0  a is made
  (def x (get coll 0))        ; 1  x is read out of coll
  (push a x)                  ; 2  x is stored into a
  (def r (if c a @[]))        ; 3  the test   4  a is handed to r
                              ; 5  b is made   6  b is handed to r
  (length r))                 ; 7  r is used   8  the exit"
    :facts {:next  [[0 1] [1 2] [2 3] [3 4] [3 5] [5 6] [4 7] [6 7] [7 8]]
            :param [[:coll 0] [:c 1]]
            :alloc [[:a 0] [:b 5]]
            :built [[:a 0] [:b 5]]
            :read  [[:x :coll 1]]
            :store [[:x :a 2]]
            :pass  [[:a :r 4] [:b :r 6]]
            :use   [[:coll 1] [:a 2] [:x 2] [:c 3] [:r 7]]}
    :check (fn [mix]
             (and (= [[:a 4]] (refused-of mix))
                  (empty? (refused-of (merge mix {:pass [[:a :r 4] [:nil :r 6]] :immediate [:nil]})))))))

  (def rx (fence 'rx :doc "A borrowing container returned where a fresh value is returned too is refused."
    :source "(defn rx [coll c]
  (def a @[])                 ; 0  a is made
  (def x (get coll 0))        ; 1  x is read out of coll
  (push a x)                  ; 2  x is stored into a
  (if c a @[]))               ; 3  the test   4  a is returned
                              ; 5  b is made   6  b is returned   7, 8  the exits"
    :facts {:next   [[0 1] [1 2] [2 3] [3 4] [3 5] [5 6] [4 7] [6 8]]
            :param  [[:coll 0] [:c 1]]
            :alloc  [[:a 0] [:b 5]]
            :built  [[:a 0] [:b 5]]
            :read   [[:x :coll 1]]
            :store  [[:x :a 2]]
            :use    [[:coll 1] [:a 2] [:x 2] [:c 3]]
            :return [[:a 4] [:b 6]]}
    :check (fn [rx] (= [[:a 4]] (refused-of rx)))))

  {:in-view in-view :fences [sv bb ob cb mix rx]})
```
