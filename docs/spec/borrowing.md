# Borrowing containers, in Datalog

<!-- audited: 2026-12-01 -->

How a container that holds only borrows takes its class, as Datalog that runs on proof.

[The ownership rules](ownership.md) state the Borrowing container rule in
words, [view](view.md) keeps the class where a rule reads it, and
[owning](owning.md) carries the class across a call. [Datalog](datalog.md)
holds the Store inside a unit rule, whose refusals choose the class, and
[liveness](liveness.md) the wait a borrow adds.

| Fact | Holds when |
|------|------------|
| `built(c, p)` | step `p` builds the container `c` from its operands alone |

| Derived | Holds when |
|---------|------------|
| `borrowing(c)` | the container `c` holds only borrows |
| `borrow(x, c, p)` | step `p` makes the borrowing container `c` borrow the value `x` |
| `borrowed(x, c, p)` | a path from a step that makes `c` borrow `x` reaches step `p` |

## The rules

| Rule | Datalog |
|------|---------|
| Borrowing container | `borrowing(c) :- refused(v, c, p), built(c, a).` where `refused` is the Store inside a unit rule's, in the round before |
| Borrowing container | `borrowing(x) :- pass(y, x, p), borrowing(y).` |
| Borrowing container | `borrowing(r) :- call(r, f, p), arg(y, i, p), itself(f, i), borrowing(y).` |
| Borrowing container | `borrow(x, c, p) :- store(x, c, p), borrowing(c).` |
| Borrowing container | `borrowed(x, c, q) :- borrow(x, c, p), next(p, q).` and `borrowed(x, c, r) :- borrowed(x, c, q), next(q, r).` |
| Borrowing container | `read(v, c, p) :- remove(v, c, p), borrowing(c).` |

A container's class is fixed where it is made ([the memory model](memory.md)),
so only a container that a step builds from its operands takes one here. Such
a step is a MakeArrayMut, a Thaw, a mutable slice or a cell
([the facts](facts.md)). A call's result may hold values its callee made, and
the Mutable capture rule governs a closure, so neither is built.

A built container is borrowing where a store into it would be refused. Each
store into it then borrows the value, whose owner waits for the container, and
each removal from it reads, so nothing taken out of it is released. A store
includes the one the Allocation operand rule derives for an operand. Every
other rule reads neither a store into a borrowing container, nor a removal
from one, nor an operand of one. A value the fiber owns keeps its own release
when a borrowing container borrows it, so the container never owns a value.

A borrow starts at the step that makes it. `borrowed` follows each path from
that step, and the wait in [liveness](liveness.md) holds only where it reaches.
So a value is not live where a step makes it for a container to borrow later,
and [made again](again.md) does not refuse `mx`.

A removal from a borrowing container reads, so the value it gives may make a
store into another built container refused. The class is therefore chosen in
rounds. Each round runs the ownership rules with the classes of the round
before, and makes borrowing each built container that a store into it
refuses. A round that adds none is the last, and every other round adds a
built container, so the rounds stop.

A block parameter handed a borrowing container is one, and so is the result
of a call that returns that container itself ([itself](itself.md)).

A crossing needs no clause. [Crossing](crossing.md) refuses a value that
borrows from a value that stays, and a borrowing container that borrows
nothing crosses as any other value does.

In `wt`, `x` is read out of `m`, so its store into `a` is refused in the first
round, and `a` is borrowing. `a` then borrows `x`, so `m` waits for the use of
`a` at step 5. In `mx`, `a` also borrows `y`, which the fiber made, so `y` is
released with `a`, after step 5.

In `rr`, `a` is borrowing, so the pop at step 4 reads `r` out of it. The store
of `r` into `b` is then refused, so `b` is borrowing in the next round, and
`a` waits for `b`.

In `fa`, `f` of [datalog](datalog.md) stores into `acc`, a parameter that no
step builds, so the store stays refused. In `n`, `x` is borrowed from `coll`.
Its store into `a` through `keep` makes `a` borrowing, and its store into
`journal` through `note` stays refused, since no step builds `journal`:

```lisp
(fn []
  (def {:fence fence :fence-of fence-of :calling calling} ((import "../spec.md")))
  (def datalog ((import "./datalog.md")))
  (def {:steps steps :ownership ownership :refusals refusals} datalog)
  (def call ((import "./call.md")))
  (def {:calls calls} call)
  (def {:released-all released-all} ((import "./capture.md")))

  (defn handed [facts sigs seed]
    "The set SEED, and each value that a pass in FACTS, or a call at an itself parameter of SIGS,
     hands one of them to."
    (def itself (set ...(get sigs :itself [])))
    (def args (get facts :arg []))
    ; borrowing(x) :- pass(y, x, p), borrowing(y).
    ; borrowing(r) :- call(r, f, p), arg(y, i, p), itself(f, i), borrowing(y).
    (def hands (concat (map (fn [[y x p]] [y x]) (get facts :pass []))
                       (mapcat (fn [[r f p]] (map (fn [[y i q]] [y r])
                                                  (filter (fn [[y i q]] (and (= q p) (contains? itself [f i])))
                                                          args)))
                               (get facts :call []))))
    (defn more [b] (filter (fn [[y x]] (and (contains? b y) (not (contains? b x)))) hands))
    (def @b seed)
    (def @found (more b))
    (while (nonempty? found)
      (assign b (union b (set ...(map (fn [[y x]] x) found))))
      (assign found (more b)))
    b)

  (defn classed [facts sigs]
    "FACTS with each store and each operand into a borrowing container as :borrow, each removal
     from one as :read, and the borrowing containers as :borrowing, under the Borrowing container
     rule and the calls of SIGS."
    (def built (set ...(map (fn [[c p]] c) (get facts :built []))))
    (defn closed [seed] (handed facts sigs seed))
    (defn split [k b]
      "[in out]: the tuples of K whose container, its second item, is in B, and the rest."
      (def ts (get facts k []))
      [(filter (fn [t] (contains? b (get t 1))) ts) (filter (fn [t] (not (contains? b (get t 1)))) ts)])
    (defn under [b]
      (def [stores kept] (split :store b))
      (def [operands rest] (split :operand b))
      (def [removes taken] (split :remove b))
      ; borrow(x, c, p) :- store(x, c, p), borrowing(c).  read(v, c, p) :- remove(v, c, p), borrowing(c).
      (merge facts {:store kept :operand rest :remove taken :borrow (concat stores operands)
                    :read (concat (get facts :read []) removes) :borrowing (->array b)}))
    ; borrowing(r) :- call(r, f, p), borrower(f).
    (def borrowers (set ...(get sigs :borrower [])))
    (def @b (closed (set ...(map (fn [[r f p]] r)
                               (filter (fn [[r f p]] (contains? borrowers f)) (get facts :call []))))))
    (def @more [nil])
    ; borrowing(c) :- refused(v, c, p), built(c, a), with the refusals of the round before.
    (while (nonempty? more)
      (let [f (under b)]
        (assign more (filter (fn [c] (and (contains? built c) (not (contains? b c))))
                             (map (fn [[v c p]] c) (refusals f (ownership f)))))
        (assign b (closed (union b (set ...more))))))
    (under b))

  (defn releases-of [facts] "The releases of FACTS once classed, as a set."
    (set ...(released-all (classed facts {}))))

  (def wt (fence 'wt :doc "a borrows x, so m waits for the use of a."
    :source "(defn wt []
  (def m @[@[1]])             ; 0  m is made
  (def x (get m 0))           ; 1  x is read out of m
  (def a @[])                 ; 2  a is made
  (push a x)                  ; 3  x is stored into a
  (length m)                  ; 4  m is used
  (length a))                 ; 5  a is used   6  the exit"
    :facts {:next  (steps 6)
            :alloc [[:m 0] [:a 2]]
            :built [[:m 0] [:a 2]]
            :read  [[:x :m 1]]
            :store [[:x :a 3]]
            :use   [[:m 1] [:a 3] [:x 3] [:m 4] [:a 5]]}
    :check (fn [wt] (= |[:a 5 6] [:m 5 6]| (releases-of wt)))))

  (def mx (fence 'mx :doc "A borrowing container borrows a value the fiber made too, which waits for it."
    :source "(defn mx [coll]
  (def a @[])                 ; 0  a is made
  (def x (get coll 0))        ; 1  x is read out of coll
  (push a x)                  ; 2  x is stored into a
  (def y (array 3))           ; 3  y is made
  (push a y)                  ; 4  y is stored into a
  (length a))                 ; 5  a is used   6  the exit"
    :facts {:next  (steps 6)
            :param [[:coll 0]]
            :alloc [[:a 0] [:y 3]]
            :built [[:a 0]]
            :read  [[:x :coll 1]]
            :store [[:x :a 2] [:y :a 4]]
            :use   [[:coll 1] [:a 2] [:x 2] [:a 4] [:y 4] [:a 5]]}
    :check (fn [mx] (= |[:a 5 6] [:y 5 6]| (releases-of mx)))))

  (def rr (fence 'rr :doc "A pop reads out of a borrowing container, so b borrows r in a later round."
    :source "(defn rr [coll]
  (def a @[])                 ; 0  a is made
  (def x (get coll 0))        ; 1  x is read out of coll
  (push a x)                  ; 2  x is stored into a
  (def b @[])                 ; 3  b is made
  (def r (pop a))             ; 4  r is read out of a
  (push b r)                  ; 5  r is stored into b
  (length b))                 ; 6  b is used   7  the exit"
    :facts {:next   (steps 7)
            :param  [[:coll 0]]
            :alloc  [[:a 0] [:b 3]]
            :built  [[:a 0] [:b 3]]
            :read   [[:x :coll 1]]
            :store  [[:x :a 2] [:r :b 5]]
            :remove [[:r :a 4]]
            :use    [[:coll 1] [:a 2] [:x 2] [:a 4] [:b 5] [:r 5] [:b 6]]}
    :check (fn [rr]
             (def c (classed rr {}))
             (and (empty? (refusals c (ownership c))) (= |[:a 6 7] [:b 6 7]| (releases-of rr))))))

  (def fa (fence 'fa :doc "A store into a parameter stays refused, since no step builds it."
    :facts (put ((fence-of datalog 'f) :facts) :built [[:a 0]])
    :check (fn [fa] (def c (classed fa {})) (= [[:x :acc 6]] (refusals c (ownership c))))))

  (def nsigs {:stored [[:keep 1 [:param 0]] [:note 0 [:free :journal]]] :itself [[:keep 0]]})

  (def n (fence 'n :doc "a borrows x, and the store of x into journal stays refused."
    :source (calling [(fence-of call 'm)] "(defn n [coll]
  (def a @[])                 ; 0  a is made
  (def x (get coll 0))        ; 1  x is read out of coll
  (keep a x)                  ; 2  x is stored into a, and a is handed to r
  (note x))                   ; 3  x is stored into journal   4  the exit")
    :facts {:next  (steps 4)
            :alloc [[:a 0]]
            :built [[:a 0]]
            :read  [[:x :coll 1]]
            :call  [[:r :keep 2] [:s :note 3]]
            :arg   [[:a 0 2] [:x 1 2] [:x 0 3]]
            :use   [[:a 2] [:x 2] [:x 3]]}
    :check (fn [n]
             (def c (classed (calls n nsigs) nsigs))
             (= [[:x :journal 3]] (refusals c (ownership c))))))

  {:handed handed :classed classed :fences [wt mx rr fa n]})
```

## Not written yet

- A native's declaration that its fresh mutable result holds only what it
  stores from its parameters, so that a call to `%thaw` or `@array` builds a
  container as a Thaw does.
