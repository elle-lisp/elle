# Removed reference, in Datalog

<!-- audited: 2026-12-01 -->

How a removal out of a container that refers to a value it does not own is refused, as Datalog that runs on proof.

[The ownership rules](ownership.md) state the Removed reference rule in words.
[Datalog](datalog.md) holds the facts and `owned`, [back](back.md) the back
stores, and [liveness](liveness.md) `defined`.

| Derived | Holds when |
|---------|------------|
| `refers(c, s)` | the store at step `s` made `c` refer to a value it does not own |
| `referring(c, p)` | a path from such a store reaches step `p`, and no step on it makes `c` again |
| `unsafe(c, p)` | the removal or overwrite out of `c` at step `p` is refused |

## The rules

| Rule | Datalog |
|------|---------|
| Removed reference | `refers(c, s) :- store(e, c, s), not owned(e, :fiber, s), not immediate(e).` |
| Removed reference | `refers(c, s) :- back(v, c, s).` |
| Removed reference | `referring(c, q) :- refers(c, s), next(s, q).` |
| Removed reference | `referring(c, r) :- referring(c, q), next(q, r), not defined(c, q).` |
| Removed reference | `unsafe(c, p) :- remove(v, c, p), referring(c, p).` |

A read names a new value, so the rules cannot say whether the value a removal
takes out of `c` is one that `c` owns or the reference. The removed value
would be released at its last use, though another owner still holds it, so
the removal is refused.

The rule reads the facts after the Borrowing container rule. A store into a
borrowing container is a borrow and makes no reference, and a removal from one
reads ([borrowing](borrowing.md)). A step that makes `c` again makes a new
value, which refers to nothing ([anew](anew.md)).

In `popback`, `b` refers to `a` after the back store at step 3, so the pop out
of `b` at step 4 is refused. Under the other rules it takes `a` out of `b`, and
releases it before its use at step 5. In `doubled`, `e` is read out of `a` and
stored into it again, so `a` refers to `e`, and the pop at step 5 is refused.
Under the other rules the pop may take out `e`, which is `b`, so `b` ends with
the pop's release and again with the release of `a`.

In `before`, the pop at step 3 comes before the store that makes `a` refer to
`e`, and is accepted. In `fresh`, each pass makes `c` again at step 1, so the
pop at step 2 reads a `c` that refers to nothing.

```lisp
(fn []
  (def proof ((import "std/proof")))
  (def {:fence fence} ((import "../spec.md")))
  (def {:ownership ownership :operands operands :steps steps} ((import "./datalog.md")))
  (def {:defined-in defined-in} ((import "./liveness.md")))
  (def {:rooted rooted} ((import "./back.md")))

  (defn removed-refs [facts owned]
    "unsafe(c, p) as [c p], under the Removed reference rule, from FACTS after the Back reference
     rounds and the OWNED that ownership returns."
    (def held (set ...(map (fn [[p [v o]]] [v p]) (filter (fn [[p [v o]]] (= o :fiber)) owned))))
    (def immediate (set ...(get facts :immediate [])))
    ; refers(c, s) :- store(e, c, s), not owned(e, :fiber, s), not immediate(e).
    ; refers(c, s) :- back(v, c, s).
    (def refers (concat (map (fn [[e c s]] [s c])
                             (filter (fn [[e c s]] (not (or (contains? held [e s]) (contains? immediate e))))
                                     (get (operands facts) 1)))
                        (map (fn [[v c s]] [s c]) (get facts :back []))))
    (def next-r (proof:relation (get facts :next)))
    (def it (proof:iteration))
    (def referring (proof:variable it "referring"))   ; [q c]
    (def step (proof:variable it "step"))             ; [[c q] r]
    ; referring(c, q) :- refers(c, s), next(s, q).
    (proof:insert referring (proof:join (proof:relation refers) next-r (fn [s c q] [q c])))
    (def defined (defined-in facts))
    (while (proof:changed? it)
      ; referring(c, r) :- referring(c, q), next(q, r), not defined(c, q).
      (proof:from-join step referring next-r (fn [q c r] [[c q] r]))
      (proof:from-antijoin referring step defined (fn [[c q] r] [r c])))
    (def at (set ...(map (fn [[q c]] [c q]) (proof:elements (proof:complete referring)))))
    ; unsafe(c, p) :- remove(v, c, p), referring(c, p).
    (distinct (map (fn [[v c p]] [c p]) (filter (fn [[v c p]] (contains? at [c p])) (get facts :remove [])))))

  (defn refs-of [facts]
    "The removals the Removed reference rule refuses in FACTS, after the Back reference rounds."
    (def all (rooted facts))
    (removed-refs all (ownership all)))

  (def popback (fence 'popback :doc "A removal out of a container a back store made refer is refused."
    :source "(defn popback []
  (def a @[])          ; 0  a is made
  (def b @[])          ; 1  b is made
  (push a b)           ; 2  b is stored into a
  (push b a)           ; 3  a is stored into b, a back store
  (def r (pop b))      ; 4  r is taken out of b: refused
  (length a))          ; 5  a is used
                       ; 6  the exit"
    :facts {:next   (steps 6)
            :alloc  [[:a 0] [:b 1]]
            :store  [[:b :a 2] [:a :b 3]]
            :remove [[:r :b 4]]
            :use    [[:a 2] [:b 2] [:b 3] [:a 3] [:b 4] [:a 5]]}
    :check (fn [popback] (= [[:b 4]] (refs-of popback)))))

  (def doubled (fence 'doubled :doc "A removal out of a container that refers inside its unit is refused."
    :source "(defn doubled []
  (def a @[])          ; 0  a is made
  (def b (array 1))    ; 1  b is made
  (push a b)           ; 2  b is stored into a
  (def e (get a 0))    ; 3  e is read out of a
  (push a e)           ; 4  e is stored into a, inside the unit
  (def r (pop a))      ; 5  r is taken out of a: refused
  (length a))          ; 6  a is used
                       ; 7  the exit"
    :facts {:next   (steps 7)
            :alloc  [[:a 0] [:b 1]]
            :store  [[:b :a 2] [:e :a 4]]
            :read   [[:e :a 3]]
            :remove [[:r :a 5]]
            :use    [[:a 2] [:b 2] [:a 3] [:a 4] [:e 4] [:a 5] [:a 6]]}
    :check (fn [doubled] (= [[:a 5]] (refs-of doubled)))))

  (def before (fence 'before :doc "A removal before the store that makes its container refer is accepted."
    :source "(defn before []
  (def a @[])          ; 0  a is made
  (def b (array 1))    ; 1  b is made
  (push a b)           ; 2  b is stored into a
  (def r (pop a))      ; 3  r is taken out of a
  (def e (get a 0))    ; 4  e is read out of a
  (push a e)           ; 5  e is stored into a, inside the unit
  (length a))          ; 6  a is used
                       ; 7  the exit"
    :facts {:next   (steps 7)
            :alloc  [[:a 0] [:b 1]]
            :store  [[:b :a 2] [:e :a 5]]
            :remove [[:r :a 3]]
            :read   [[:e :a 4]]
            :use    [[:a 2] [:b 2] [:a 3] [:a 4] [:a 5] [:e 5] [:a 6]]}
    :check (fn [before] (empty? (refs-of before)))))

  (def fresh (fence 'fresh :doc "A container made again refers to nothing."
    :source "(defn fresh [xs]
  (each x in xs              ; 0  the loop head
    (def c @[@[1] @[2]])     ; 1  c is made
    (pop c)                  ; 2  [:out 2] is taken out of c
    (def e (get c 0))        ; 3  e is read out of c
    (push c e)))             ; 4  e is stored into c, and the loop goes back to 0
                             ; 5  the exit"
    :facts {:next   [[0 1] [1 2] [2 3] [3 4] [4 0] [0 5]]
            :alloc  [[:c 1]]
            :remove [[[:out 2] :c 2]]
            :read   [[:e :c 3]]
            :store  [[:e :c 4]]
            :use    [[:c 2] [:c 3] [:c 4] [:e 4]]}
    :check (fn [fresh] (empty? (refs-of fresh)))))

  {:removed-refs removed-refs :fences [popback doubled before fresh]})
```
