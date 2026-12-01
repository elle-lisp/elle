# Calls to a function that removes

<!-- audited: 2026-12-01 -->

Hand-built units in which a value read before a call that removes out of its container is live after it, each checked against the Removing call rule.

[Removing](removing.md) states the Removing call rule and defines `drop1` and
`pop-top`, the callees here. [Removal](removal.md) holds `u`, whose removal
lies inside one function.

In `rz`, `x` is read out of `a` before the call to `drop1` and used after it,
so the call refuses `x`. Where nothing uses `x` after the call, nothing is
refused. In `rz2`, `z` is read out of `x`, so either may be the removed one. In
`ps`, `x` is read out of the definition `stack`, and in `pk` out of the
closure `k`, before a call that removes out of it. In `rf`, `c` refers to `e`,
which `d` holds, so `c` is refused while it lives, as `u` waits. Where nothing
reads `c` after the call, it still lives while `w`, which it dies with, is
used:

```lisp
(fn []
  (def {:fence fence :fence-of fence-of :calling calling} ((import "../spec.md")))
  (def {:steps steps} ((import "./datalog.md")))
  (def removing ((import "./removing.md")))
  (def {:removes-of removes-of :removing-refusals removing-refusals} removing)
  (def drop1-fence (fence-of ((import "./owning.md")) 'drop1))
  (def pop-top (fence-of removing 'pop-top))
  (def sigs {:removes [[:drop1 [:param 0]]]})

  (def ps (fence 'ps :doc "x, read out of stack and live after a call that removes out of it, is refused."
    :source (calling [pop-top] "(defn ps []
  (def x (get stack 0))       ; 0  x is read out of stack
  (pop-top)                   ; 1  the call removes out of stack
  (length x))                 ; 2  x is used   3  the exit")
    :facts {:next (steps 3) :free [:stack] :read [[:x :stack 0]] :call [[:r :pop-top 1]]
            :use [[:stack 0] [:x 2]]}
    :check (fn [ps]
             (def psigs {:removes [[:pop-top [:free :stack]]]})
             (and (= [[:x 1]] (removing-refusals ps psigs))
                  (= [[:ps [:free :stack]]] (removes-of :ps (put ps :free []) psigs))))))

  (def pk (fence 'pk :doc "x, read out of k and live after a call that removes out of k, is refused."
    :source "(defn pk []
  (def s @[@[1]])             ; 0  s is made
  (def k (fn [& op]           ; 1  k is made, and captures s
    (if (empty? op) (get s 0) (pop s))))
  (def x (k))                 ; 2  x is read out of k
  (k :pop)                    ; 3  the call removes out of k
  (length x))                 ; 4  x is used   5  the exit"
    :facts {:next (steps 5) :alloc [[:s 0] [:k 1]] :capture [[:s :k 1]] :read [[:x :k 2]]
            :call [[:r :k 3]] :use [[:k 2] [:k 3] [:x 4]]}
    :check (fn [pk] (= [[:x 3]] (removing-refusals pk {:removes [[:k :closure]]})))))

  (def rz (fence 'rz :doc "x, read out of a and live after a call that removes out of a, is refused."
    :source (calling [drop1-fence] "(defn rz []
  (def a @[@[1]])             ; 0  a is made
  (def x (get a 0))           ; 1  x is read out of a
  (drop1 a)                   ; 2  a is passed to drop1
  (length x))                 ; 3  x is used   4  the exit")
    :facts {:next (steps 4) :alloc [[:a 0]] :read [[:x :a 1]] :call [[:r :drop1 2]]
            :arg [[:a 0 2]] :use [[:a 1] [:a 2] [:x 3]]}
    :check (fn [rz] (and (= [[:x 2]] (removing-refusals rz sigs))
                         (empty? (removing-refusals (put rz :use [[:a 1] [:a 2]]) sigs))
                         (empty? (removing-refusals rz {}))))))

  (def rz2 (fence 'rz2 :doc "Each value whose chain of owners reaches a may be the removed one."
    :source (calling [drop1-fence] "(defn rz2 []
  (def a @[@[@[1]]])          ; 0  a is made
  (def x (get a 0))           ; 1  x is read out of a
  (def z (get x 0))           ; 2  z is read out of x
  (drop1 a)                   ; 3  a is passed to drop1
  (length z))                 ; 4  z is used   5  the exit")
    :facts {:next (steps 5) :alloc [[:a 0]] :read [[:x :a 1] [:z :x 2]] :call [[:r :drop1 3]]
            :arg [[:a 0 3]] :use [[:a 1] [:x 2] [:a 3] [:z 4]]}
    :check (fn [rz2] (= |[:x 3] [:z 3]| (set ...(removing-refusals rz2 sigs))))))

  (def rf (fence 'rf :doc "A container that refers to a value the call may remove is refused while it lives."
    :source (calling [drop1-fence] "(defn rf []
  (def w @[])          ; 0  w is made
  (def c @[])          ; 1  c is made
  (push w c)           ; 2  c is stored into w
  (def d @[])          ; 3  d is made
  (push c d)           ; 4  d is stored into c
  (def x (array 1))    ; 5  x is made
  (push d x)           ; 6  x is stored into d
  (def e (get d 0))    ; 7  e is read out of d
  (push c e)           ; 8  e is stored into c, inside the unit
  (drop1 d)            ; 9  d is passed to drop1
  (def g (get c 1))    ; 10 g is read out of c
  (length g)           ; 11 g is used
  (length w))          ; 12 w is used
                       ; 13 the exit")
    :facts {:next  (steps 13)
            :alloc [[:w 0] [:c 1] [:d 3] [:x 5]]
            :read  [[:e :d 7] [:g :c 10]]
            :store [[:c :w 2] [:d :c 4] [:x :d 6] [:e :c 8]]
            :call  [[:r :drop1 9]]
            :arg   [[:d 0 9]]
            :use   [[:w 2] [:c 2] [:c 4] [:d 4] [:d 6] [:x 6] [:d 7] [:c 8] [:e 8] [:d 9]
                    [:c 10] [:g 11] [:w 12]]}
    :check (fn [rf]
             ; rf with no read of g: c dies with w, which is used at 12.
             (def unread (merge rf {:read [[:e :d 7]]
                                    :use (filter (fn [u] (not (contains? |[:c 10] [:g 11]| u)))
                                                 (rf :use))}))
             (and (= [[:c 9]] (removing-refusals rf sigs))
                  (= [[:c 9]] (removing-refusals unread sigs))))))

  {:fences [ps pk rz rz2 rf]})
```
