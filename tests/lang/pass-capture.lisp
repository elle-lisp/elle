(elle/epoch 20)
# audited: 2026-12-01
# Each pass of a loop binds bindings of its own, so closures made on two passes share no mutable binding.
# docs/bindings.md
#
# The counter-factual: inside a function, a captured mutable binding a loop
# binds lived in one cell per call. Every closure the loop made then read and
# wrote the cell of the last pass, and each counter below read [11 12 13].

(defn two-counters [bumps]
  "Call the first of the two closures in BUMPS twice, then the second once."
  (def [a b] (freeze bumps))
  [(a) (a) (b)])

(defn by-let []
  (def bumps @[])
  (var i 0)
  (while (< i 2)
    (let [@n (* i 10)]
      (push bumps
            (fn []
              (assign n (+ n 1))
              n)))
    (assign i (+ i 1)))
  (two-counters bumps))
(assert (= (by-let) [1 2 11]) "a let in a loop body binds on each pass")

(defn by-var []
  (def bumps @[])
  (var i 0)
  (while (< i 2)
    (var n (* i 10))
    (push bumps
          (fn []
            (assign n (+ n 1))
            n))
    (assign i (+ i 1)))
  (two-counters bumps))
(assert (= (by-var) [1 2 11]) "a var in a loop body binds on each pass")

(defn by-block []
  (def bumps @[])
  (var i 0)
  (while (< i 2)
    (block (var n (* i 10))
      (push bumps
            (fn []
              (assign n (+ n 1))
              n)))
    (assign i (+ i 1)))
  (two-counters bumps))
(assert (= (by-block) [1 2 11]) "a block in a loop body binds on each pass")

(defn by-each []
  (def bumps @[])
  (each i [0 1]
    (var n (* i 10))
    (push bumps
          (fn []
            (assign n (+ n 1))
            n)))
  (two-counters bumps))
(assert (= (by-each) [1 2 11]) "an each body binds on each pass")

(defn by-forever []
  (def bumps @[])
  (var i 0)
  (forever
    (var n (* i 10))
    (push bumps
          (fn []
            (assign n (+ n 1))
            n))
    (assign i (+ i 1))
    (when (= i 2) (break)))
  (two-counters bumps))
(assert (= (by-forever) [1 2 11]) "a forever body binds on each pass")

(defn by-forever-block []
  (def bumps @[])
  (var i 0)
  (forever
    (block (var n (* i 10))
      (push bumps
            (fn []
              (assign n (+ n 1))
              n)))
    (assign i (+ i 1))
    (when (= i 2) (break)))
  (two-counters bumps))
(assert (= (by-forever-block) [1 2 11])
        "a block in a forever body binds on each pass")

(defn by-inner-loop []
  (def bumps @[])
  (var o 0)
  (while (< o 1)
    (var i 0)
    (while (< i 2)
      (var n (* i 10))
      (push bumps
            (fn []
              (assign n (+ n 1))
              n))
      (assign i (+ i 1)))
    (assign o (+ o 1)))
  (two-counters bumps))
(assert (= (by-inner-loop) [1 2 11]) "an inner loop binds on each of its passes")

(def top-bumps @[])
(var top-i 0)
(while (< top-i 2)
  (var n (* top-i 10))
  (push top-bumps
        (fn []
          (assign n (+ n 1))
          n))
  (assign top-i (+ top-i 1)))
(assert (= (two-counters top-bumps) [1 2 11])
        "a top-level loop binds on each pass")

# Two closures of one pass share that pass's binding, and see each other's
# writes; a closure of another pass sees none of them.
(defn one-pass-shares []
  (def readers @[])
  (def writers @[])
  (var i 0)
  (while (< i 2)
    (var n i)
    (push readers (fn [] n))
    (push writers (fn [] (assign n (+ n 100))))
    (assign i (+ i 1)))
  (def [r0 r1] (freeze readers))
  (def [w0 _] (freeze writers))
  (w0)
  [(r0) (r1)])
(assert (= (one-pass-shares) [100 1])
        "a write reaches its own pass's readers alone")
