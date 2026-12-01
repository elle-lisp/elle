# Reads out of a kept container

<!-- audited: 2026-11-30 -->

Hand-built units in which a loop reads out of a container, each checked against the Made again while live rule.

[Made again while live](again.md) states the rule, and its module holds
`again`, which each unit below reads. [Borrowing](borrowing.md) holds
`classed`, which makes `out` a borrowing container in each unit that builds
one, so `out` keeps each value it borrows live.

A filter that reads each element out of a parameter, as `fl` does, is not
refused, and neither is a list reversal that walks down its list, as `rw` does.
In `nr`, the container `r` is read out of a parameter, so no read is refused.

In `wf` a jump hands `ys` a new array, in `rp` a removal makes `s`, and in `nm`
a read takes `r` out of the `m` each pass makes. Each refuses its read of `h`:

```lisp
(fn []
  (def {:fence fence} ((import "../spec.md")))
  (def {:again again} ((import "./again.md")))
  (def {:classed classed} ((import "./borrowing.md")))

  (defn refused-of [facts] "The refusals of FACTS once classed, as a set."
    (set ...(again (classed facts {}))))

  (def fl (fence 'fl :doc "A read out of a parameter makes no value again."
    :source "(defn fl [xs c]
  (def out @[])               ; 0  out is made
  (while c                    ; 1  the loop head, and the test
    (push out (get xs 0)))    ; 2  x is read out of xs   3  x is stored into out
  (length out))               ; 4  out is used   5  the exit"
    :facts {:next  [[0 1] [1 2] [2 3] [3 1] [1 4] [4 5]]
            :alloc [[:out 0]]
            :built [[:out 0]]
            :read  [[:x :xs 2]]
            :store [[:x :out 3]]
            :use   [[:xs 2] [:out 3] [:x 3] [:out 4]]}
    :check (fn [fl] (empty? (refused-of fl)))))

  (def rw (fence 'rw :doc "A walk hands ys a value read out of it, so its reads make nothing."
    :source "(defn rw [xs]
  (def @acc ())
  (def @ys xs)                     ; 0  xs is handed to ys
  (while (pair? ys)                ; 1  the loop head   2  ys is used
    (let [h (first ys)]            ; 3  h is read out of ys
      (assign acc (pair h acc))    ; 4  n is made, with h and acc as operands   5  n is handed to acc
      (assign ys (rest ys))))      ; 6  t is read out of ys   7  t is handed to ys
  acc)                             ; 8  acc is used   9  the exit"
    :facts {:next      [[0 1] [1 2] [2 3] [3 4] [4 5] [5 6] [6 7] [7 1] [2 8] [8 9]]
            :alloc     [[:n 4]]
            :read      [[:h :ys 3] [:t :ys 6]]
            :operand   [[:h :n 4] [:acc :n 4]]
            :immutable [:n]
            :pass      [[:xs :ys 0] [:n :acc 5] [:t :ys 7]]
            :use       [[:ys 2] [:ys 3] [:h 4] [:acc 4] [:ys 6] [:acc 8]]}
    :check (fn [rw] (empty? (refused-of rw)))))

  (def nr (fence 'nr :doc "A container read out of a parameter is made again by no pass."
    :source "(defn nr [rows c]
  (def out @[])               ; 0  out is made
  (while c                    ; 1  the loop head, and the test
    (let [r (get rows 0)]     ; 2  r is read out of rows
      (push out (get r 0))))  ; 3  h is read out of r   4  h is stored into out
  (length out))               ; 5  out is used   6  the exit"
    :facts {:next  [[0 1] [1 2] [2 3] [3 4] [4 1] [1 5] [5 6]]
            :alloc [[:out 0]]
            :built [[:out 0]]
            :read  [[:r :rows 2] [:h :r 3]]
            :store [[:h :out 4]]
            :use   [[:rows 2] [:r 3] [:out 4] [:h 4] [:out 5]]}
    :check (fn [nr] (empty? (refused-of nr)))))

  (def wf (fence 'wf :doc "A jump that hands ys a new array makes it again."
    :source "(defn wf [c]
  (def out @[])               ; 0  out is made
  (def @ys @[@[1]])           ; 1  z is made   2  z is handed to ys
  (while c                    ; 3  the loop head, and the test
    (push out (get ys 0))     ; 4  h is read out of ys   5  h is stored into out
    (assign ys @[@[1]]))      ; 6  w is made   7  w is handed to ys
  (length out))               ; 8  out is used   9  the exit"
    :facts {:next  [[0 1] [1 2] [2 3] [3 4] [4 5] [5 6] [6 7] [7 3] [3 8] [8 9]]
            :alloc [[:out 0] [:z 1] [:w 6]]
            :built [[:out 0]]
            :read  [[:h :ys 4]]
            :store [[:h :out 5]]
            :pass  [[:z :ys 2] [:w :ys 7]]
            :use   [[:ys 4] [:out 5] [:h 5] [:out 8]]}
    :check (fn [wf] (= |[:h 4]| (refused-of wf)))))

  (def rp (fence 'rp :doc "A removal makes s again, so the read of h out of it makes h."
    :source "(defn rp [stack c]
  (def out @[])               ; 0  out is made
  (while c                    ; 1  the loop head, and the test
    (let [s (pop stack)]      ; 2  s is taken out of stack
      (push out (get s 0))))  ; 3  h is read out of s   4  h is stored into out
  (length out))               ; 5  out is used   6  the exit"
    :facts {:next   [[0 1] [1 2] [2 3] [3 4] [4 1] [1 5] [5 6]]
            :alloc  [[:out 0]]
            :built  [[:out 0]]
            :remove [[:s :stack 2]]
            :read   [[:h :s 3]]
            :store  [[:h :out 4]]
            :use    [[:stack 2] [:s 3] [:out 4] [:h 4] [:out 5]]}
    :check (fn [rp] (= |[:s 2] [:h 3]| (refused-of rp)))))

  (def nm (fence 'nm :doc "A read out of a container each pass makes is made again."
    :source "(defn nm [c]
  (def out @[])               ; 0  out is made
  (while c                    ; 1  the loop head, and the test
    (let [m @[@[@[1]]]        ; 2  m is made
          r (get m 0)]        ; 3  r is read out of m
      (push out (get r 0))))  ; 4  h is read out of r   5  h is stored into out
  (length out))               ; 6  out is used   7  the exit"
    :facts {:next  [[0 1] [1 2] [2 3] [3 4] [4 5] [5 1] [1 6] [6 7]]
            :alloc [[:out 0] [:m 2]]
            :built [[:out 0]]
            :read  [[:r :m 3] [:h :r 4]]
            :store [[:h :out 5]]
            :use   [[:m 3] [:r 4] [:out 5] [:h 5] [:out 6]]}
    :check (fn [nm] (= |[:m 2] [:r 3] [:h 4]| (refused-of nm)))))

  {:fences [fl rw nr wf rp nm]})
```
