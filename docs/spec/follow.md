# Waits that follow a value

<!-- audited: 2026-12-01 -->

Hand-built units in which a wait on what a value borrows follows the value, each checked against the liveness rules.

[Liveness](liveness.md) states the rules, and its module holds `liveness` and
the Allocation operand wait that each unit below reads.
[Captures](capture.md) holds the Immutable capture wait, and
[made again](again.md) the refusal `rows` must not draw.

In `p`, `v` borrows `x`, which `m` holds, so `x` stays live while `v` is, and
`m` stays live until the use of `v` at step 6.

In `hw`, the `then` arm hands `v` to `r`, and `v` borrows `x`, which `m` holds.
So `m` stays live until the use of `r` at step 7.

In `lx`, each pass makes `y` and hands it to `x`. The next pass makes `y`
again, while `x` still holds the old one, which borrows `h` out of `m`. So `m`
stays live until the use of `x` at step 8.

In `pv`, `b` holds `v`, and `acc` holds `b`. So `v` is reached until the use
of `e` at step 11, and `m`, which holds the `x` that `v` borrows, stays live
until then. In `hv`, `r` carries `v`, and `acc` holds `r`, so `m` stays live
until the use of `e` at step 10.

In `rows`, `acc` holds each `row`, and each `row` holds a `y`. Container waits
reads `live-as`, so the old `row` is not live where the next pass makes `row`
again, and nothing is refused.

In `kj`, the closures `k` and `j` each capture the immutable `a` late. The
first capture moves `a` into `k`, so the fiber holds `a` no more and the
capture by `j` makes no store. `k` then waits for the last use of `j` at step
5.

In `pk`, `acc` holds the closure `k`, which borrows the immutable `x` out of
`m`. The fiber does not own `x`, so the late capture makes no store, and `m` is
released after the use of `e` at step 6:

```lisp
(fn []
  (def {:fence fence} ((import "../spec.md")))
  (def {:ownership ownership :steps steps} ((import "./datalog.md")))
  (def {:liveness liveness :operand operand :live-steps live-steps} ((import "./liveness.md")))
  (def {:again again} ((import "./again.md")))
  (def {:judged judged :with-captures with-captures} ((import "./capture.md")))

  (def p (fence 'p :doc "An immutable value keeps the owner of its operand live."
    :source "(defn p []
  (def m @[])          ; 0  m is made
  (def y @[1])         ; 1  y is made
  (push m y)           ; 2  y is stored into m
  (def x (get m 0))    ; 3  x is read out of m
  (def v (pair x ()))  ; 4  v is made, with x as an operand
  (length m)           ; 5  m is used
  (length (first v)))  ; 6  v is used
                       ; 7  the exit"
    :facts {:next      (steps 7)
            :alloc     [[:m 0] [:y 1] [:v 4]]
            :read      [[:x :m 3]]
            :store     [[:y :m 2]]
            :operand   [[:x :v 4]]
            :immutable [:v]
            :use       [[:m 2] [:y 2] [:m 3] [:x 4] [:m 5] [:v 6]]}
    :check (fn [p] (= [1 2 3 4 5 6] (live-steps (liveness p (ownership p) operand) :m)))))

  (def hw (fence 'hw
    :doc "A wait on a value holds while the parameter it was handed to is live."
    :source "(defn hw [c]
  (def m @[@[1]])            ; 0  m is made
  (def x (get m 0))          ; 1  x is read out of m
  (def r (if c               ; 2  the test
           (pair x ())       ; 3  v is made, with x as an operand   4  v is handed to r
           (array)))         ; 5  u is made                         6  u is handed to r
  (length r))                ; 7  r is used
                             ; 8  the exit"
    :facts {:next      [[0 1] [1 2] [2 3] [3 4] [4 7] [2 5] [5 6] [6 7] [7 8]]
            :alloc     [[:m 0] [:v 3] [:u 5]]
            :read      [[:x :m 1]]
            :operand   [[:x :v 3]]
            :immutable [:v]
            :pass      [[:v :r 4] [:u :r 6]]
            :use       [[:m 1] [:x 3] [:r 7]]}
    :check (fn [hw] (= [1 2 3 4 5 6 7] (live-steps (liveness hw (ownership hw) operand) :m)))))

  (def lx (fence 'lx
    :doc "A parameter carries the old value past the step that makes its name again."
    :source "(defn lx [c]
  (def m @[@[1]])              ; 0  m is made
  (def i (pair 0 ()))          ; 1  i is made
  (def @x i)                   ; 2  i is handed to x
  (while true                  ; 3  the loop head
    (let [h (get m 0)          ; 4  h is read out of m
          y (pair h ())]       ; 5  y is made, with h as an operand
      (if c (assign x y) (break))))   ; 6  the test    7  y is handed to x
  (length (first x)))          ; 8  x is used   9  the exit"
    :facts {:next      [[0 1] [1 2] [2 3] [3 4] [4 5] [5 6] [6 7] [7 3] [6 8] [8 9]]
            :alloc     [[:m 0] [:i 1] [:y 5]]
            :read      [[:h :m 4]]
            :operand   [[:h :y 5]]
            :immutable [:i :y]
            :pass      [[:i :x 2] [:y :x 7]]
            :use       [[:m 4] [:h 5] [:x 8]]}
    :check (fn [lx] (= [1 2 3 4 5 6 7 8] (live-steps (liveness lx (ownership lx) operand) :m)))))

  (def pv (fence 'pv :doc "A wait on what v borrows holds while a container holds v."
    :source "(defn pv []
  (def m @[])          ; 0  m is made
  (def y @[1])         ; 1  y is made
  (push m y)           ; 2  y is stored into m
  (def x (get m 0))    ; 3  x is read out of m
  (def v (pair x ()))  ; 4  v is made, with x as an operand
  (length m)           ; 5  m is used
  (def b @[])          ; 6  b is made
  (push b v)           ; 7  v is stored into b
  (def acc @[])        ; 8  acc is made
  (push acc b)         ; 9  b is stored into acc
  (def e (get acc 0))  ; 10 e is read out of acc
  (length e))          ; 11 e is used
                       ; 12 the exit"
    :facts (merge p:facts
                  {:next  (steps 12)
                   :alloc [[:m 0] [:y 1] [:v 4] [:b 6] [:acc 8]]
                   :read  [[:x :m 3] [:e :acc 10]]
                   :store [[:y :m 2] [:v :b 7] [:b :acc 9]]
                   :use   [[:m 2] [:y 2] [:m 3] [:x 4] [:m 5] [:b 7] [:v 7] [:acc 9] [:b 9]
                           [:acc 10] [:e 11]]})
    :check (fn [pv] (= [1 2 3 4 5 6 7 8 9 10 11]
                       (live-steps (liveness pv (ownership pv) operand) :m)))))

  (def hv (fence 'hv :doc "A wait on what v borrows holds while a container holds the r that carries v."
    :source "(defn hv [c]
  (def m @[@[1]])            ; 0  m is made
  (def x (get m 0))          ; 1  x is read out of m
  (def r (if c               ; 2  the test
           (pair x ())       ; 3  v is made, with x as an operand   4  v is handed to r
           (array)))         ; 5  u is made                         6  u is handed to r
  (def acc @[])              ; 7  acc is made
  (push acc r)               ; 8  r is stored into acc
  (def e (get acc 0))        ; 9  e is read out of acc
  (length e))                ; 10 e is used
                             ; 11 the exit"
    :facts (merge hw:facts
                  {:next  [[0 1] [1 2] [2 3] [3 4] [4 7] [2 5] [5 6] [6 7] [7 8] [8 9] [9 10] [10 11]]
                   :alloc [[:m 0] [:v 3] [:u 5] [:acc 7]]
                   :read  [[:x :m 1] [:e :acc 9]]
                   :store [[:r :acc 8]]
                   :use   [[:m 1] [:x 3] [:acc 8] [:r 8] [:acc 9] [:e 10]]})
    :check (fn [hv] (= [1 2 3 4 5 6 7 8 9 10]
                       (live-steps (liveness hv (ownership hv) operand) :m)))))

  (def rows (fence 'rows :doc "A row that acc holds is not live where the next pass makes it again."
    :source "(defn rows [c]
  (def acc @[])                 ; 0  acc is made
  (while c                      ; 1  the loop head
    (let [row @[]]              ; 2  row is made
      (push row (array 1))      ; 3  y is made   4  y is stored into row
      (push acc row)))          ; 5  row is stored into acc
  (length acc))                 ; 6  acc is used   7  the exit"
    :facts {:next  [[0 1] [1 2] [2 3] [3 4] [4 5] [5 1] [1 6] [6 7]]
            :alloc [[:acc 0] [:row 2] [:y 3]]
            :store [[:y :row 4] [:row :acc 5]]
            :use   [[:y 4] [:row 4] [:acc 5] [:row 5] [:acc 6]]}
    :check (fn [rows] (empty? (again rows)))))

  (def pk (fence 'pk :doc "An immutable capture the fiber does not own waits while a container holds the closure."
    :source "(defn pk []
  (def m @[(array 1)])        ; 0  m is made
  (def x (get m 0))           ; 1  x is read out of m
  (def k (fn [] (length x)))  ; 2  k is made, and captures x
  (def acc @[])               ; 3  acc is made
  (push acc k)                ; 4  k is stored into acc
  (def e (get acc 0))         ; 5  e is read out of acc
  (e))                        ; 6  e is used
                              ; 7  the exit"
    :facts {:next      (steps 7)
            :alloc     [[:m 0] [:k 2] [:acc 3]]
            :read      [[:x :m 1] [:e :acc 5]]
            :immutable [:x]
            :capture   [[:x :k 2]]
            :store     [[:k :acc 4]]
            :use       [[:m 1] [:acc 4] [:k 4] [:acc 5] [:e 6]]}
    :check (fn [pk] (and (= [[:k :acc 4]] ((with-captures pk) :store))
                         (= [[:m 6 7] [:acc 6 7]] (judged pk))))))

  (def kj (fence 'kj :doc "A second late capture of an immutable value borrows it, and the first closure waits."
    :source "(defn kj []
  (def a (list 1 2))          ; 0  a is made
  (def k (fn [] (length a)))  ; 1  k is made, and captures a
  (def j (fn [] (first a)))   ; 2  j is made, and captures a
  (length a)                  ; 3  a is used
  (k)                         ; 4  k is used
  (j))                        ; 5  j is used
                              ; 6  the exit"
    :facts {:next      (steps 6)
            :alloc     [[:a 0] [:k 1] [:j 2]]
            :immutable [:a]
            :capture   [[:a :k 1] [:a :j 2]]
            :use       [[:a 3] [:k 4] [:j 5]]}
    :check (fn [kj] (and (= [[:a :k 1]] ((with-captures kj) :store))
                         (= [[:k 5 6] [:j 5 6]] (judged kj))))))

  {:fences [p hw lx pv hv rows pk kj]})
```
