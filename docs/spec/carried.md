# A borrowing container handed on

<!-- audited: 2026-11-30 -->

Hand-built units in which a borrowing container keeps its class through a block parameter and through a call that returns it itself.

[Borrowing](borrowing.md) states the Borrowing container rule, and its module
holds `classed`, which each unit below reads. [Call](call.md) derives the pass
or the read that a call at an itself parameter gives.

In `pb`, both arms hand the borrowing `a` to `r`, so `r` is borrowing, and the
pop at step 6 reads `e` out of it. Nothing releases `e`, and `r` is released
after its use at step 8.

In `ik`, `a` is used after the call to `id`, so `r` is read out of `a`
([call](call.md)) and is the same container. `r` is borrowing, so the pop at
step 4 reads `e` out of it, and `a` waits for the use of `e` at step 6:

```lisp
(fn []
  (def {:fence fence :fence-of fence-of :calling calling} ((import "../spec.md")))
  (def {:steps steps} ((import "./datalog.md")))
  (def {:calls calls} ((import "./call.md")))
  (def {:released-all released-all} ((import "./capture.md")))
  (def return ((import "./return.md")))
  (def {:classed classed} ((import "./borrowing.md")))

  (defn releases-of [facts sigs] "The releases of FACTS once classed under SIGS, as a set."
    (set ...(released-all (classed facts sigs))))

  (def pb (fence 'pb :doc "A block parameter handed a borrowing container is one, so the pop reads e out of r."
    :source "(defn pb [coll c]
  (def a @[])                 ; 0  a is made
  (def x (get coll 0))        ; 1  x is read out of coll
  (push a x)                  ; 2  x is stored into a
  (def r (if c a a))          ; 3  the test   4  a is handed to r   5  a is handed to r
  (def e (pop r))             ; 6  e is read out of r
  (length e)                  ; 7  e is used
  (length r))                 ; 8  r is used   9  the exit"
    :facts {:next   [[0 1] [1 2] [2 3] [3 4] [3 5] [4 6] [5 6] [6 7] [7 8] [8 9]]
            :param  [[:coll 0] [:c 1]]
            :alloc  [[:a 0]]
            :built  [[:a 0]]
            :read   [[:x :coll 1]]
            :store  [[:x :a 2]]
            :pass   [[:a :r 4] [:a :r 5]]
            :remove [[:e :r 6]]
            :use    [[:coll 1] [:a 2] [:x 2] [:c 3] [:r 6] [:e 7] [:r 8]]}
    :check (fn [pb] (= |[:r 8 9]| (releases-of pb {})))))

  (def isigs {:itself [[:id 0]]})

  (def ik (fence 'ik :doc "A call that returns a borrowing container itself gives one, so the pop reads e out of r."
    :source (calling [(fence-of return 'id)] "(defn ik [coll]
  (def a @[])                 ; 0  a is made
  (def x (get coll 0))        ; 1  x is read out of coll
  (push a x)                  ; 2  x is stored into a
  (def r (id a))              ; 3  r is read out of a
  (def e (pop r))             ; 4  e is read out of r
  (length a)                  ; 5  a is used
  (length e))                 ; 6  e is used   7  the exit")
    :facts {:next   (steps 7)
            :param  [[:coll 0]]
            :alloc  [[:a 0]]
            :built  [[:a 0]]
            :read   [[:x :coll 1]]
            :store  [[:x :a 2]]
            :call   [[:r :id 3]]
            :arg    [[:a 0 3]]
            :remove [[:e :r 4]]
            :use    [[:coll 1] [:a 2] [:x 2] [:a 3] [:r 4] [:a 5] [:e 6]]}
    :check (fn [ik] (= |[:a 6 7]| (releases-of (calls ik isigs) isigs)))))

  {:fences [pb ik]})
```
