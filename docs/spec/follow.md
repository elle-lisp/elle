# Waits that follow a value

<!-- audited: 2026-11-30 -->

Hand-built units in which a wait on what a value borrows follows the value, each checked against the liveness rules.

[Liveness](liveness.md) states the rules, and its module holds `liveness` and
the Allocation operand wait that each unit below reads.

In `p`, `v` borrows `x`, which `m` holds, so `x` stays live while `v` is, and
`m` stays live until the use of `v` at step 6.

In `hw`, the `then` arm hands `v` to `r`, and `v` borrows `x`, which `m` holds.
So `m` stays live until the use of `r` at step 7.

In `lx`, each pass makes `y` and hands it to `x`. The next pass makes `y`
again, while `x` still holds the old one, which borrows `h` out of `m`. So `m`
stays live until the use of `x` at step 8:

```lisp
(fn []
  (def {:fence fence} ((import "../spec.md")))
  (def {:ownership ownership :steps steps} ((import "./datalog.md")))
  (def {:liveness liveness :operand operand :live-steps live-steps} ((import "./liveness.md")))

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

  {:fences [p hw lx]})
```
