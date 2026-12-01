(elle/epoch 20)
# audited: 2026-12-01
# A captured binding a loop binds takes a cell on each pass, and each pass releases its own.
# docs/impl/region/cells.md
#
# The sidecar arms guardfree, so a release that frees a cell a closure still
# reads faults.
#
# The trap: a `def` or `var` in a loop body mints its cell in the `Begin`
# that holds the pass, and functionalization ends that `Begin` with the jump
# back to the loop's head. The counter-factual releases the cell at that
# `Begin`'s own node, after the jump, where it never runs: each pass leaks
# its cell and the cell's content, at top level too. A `let` holds its cell in
# a scope of its own, which ends before the jump, so it hides the leak.
#
# A `break` out of a pass jumps over the release of that pass's cell, so each
# break row strands one cell per call when the break's point copies nothing.
#
# Each subject runs `calls` times after as many warm calls, so a per-call cost
# reads `calls` or a multiple, and `slack` covers the window's own bookkeeping.

(include-file "gauge/window.lisp")

(def calls 200)
(def slack 20)
(def bounded? (bounded-by slack))

(defn let-in-place []
  (var acc 0)
  (var i 0)
  (while (< i 3)
    (let [@s @[i]]
      (assign
        acc
        (+ acc
           ((fn []
              (assign s @[(+ 1 (get s 0))])
              (get s 0))))))
    (assign i (+ i 1)))
  acc)

(defn var-in-place []
  (var acc 0)
  (var i 0)
  (while (< i 3)
    (var s @[i])
    (assign
      acc
      (+ acc
         ((fn []
            (assign s @[(+ 1 (get s 0))])
            (get s 0)))))
    (assign i (+ i 1)))
  acc)

(defn var-read-only []
  (var acc 0)
  (var i 0)
  (while (< i 3)
    (var s @[i])
    (def cl (fn [] (get s 0)))
    (assign acc (+ acc (cl)))
    (assign i (+ i 1)))
  acc)

(defn var-escaping []
  (def bumps @[])
  (var i 0)
  (while (< i 3)
    (var n (* i 10))
    (push bumps
          (fn []
            (assign n (+ n 1))
            n))
    (assign i (+ i 1)))
  (def [a b c] (freeze bumps))
  [(a) (a) (b) (c)])

(defn block-var []
  (var acc 0)
  (var i 0)
  (while (< i 3)
    (block (var s @[i])
      (assign acc (+ acc ((fn [] (get s 0))))))
    (assign i (+ i 1)))
  acc)

(defn inner-loop []
  (var acc 0)
  (var o 0)
  (while (< o 2)
    (var s @[o])
    (var j 0)
    (while (< j 2)
      (assign
        acc
        (+ acc
           ((fn []
              (assign s @[(+ 1 (get s 0))])
              (get s 0)))))
      (assign j (+ j 1)))
    (assign o (+ o 1)))
  acc)

(defn let-break []
  (var n 0)
  (forever
    (let [@done false
          g (fn [] (assign done true))]
      (assign n (+ n 1))
      (when (> n 2) (g))
      (when done (break))))
  n)

(defn var-break []
  (var n 0)
  (while true
    (var s @[n])
    (assign n (+ n 1))
    (when (> ((fn [] (get s 0))) 1) (break)))
  n)

(defn map-break []
  (var n 0)
  (forever
    (let [@done false
          vals (map (fn [x]
                      (when (> x 2) (assign done true))
                      x) [n])]
      (assign n (+ n 1))
      (when done (break))))
  n)

(defn drive [label subject expected]
  "Assert that SUBJECT answers EXPECTED, and that its calls leave nothing live."
  (assert (= (subject) expected) (string label " computes " expected))
  (def [objects regions] (measure-both subject calls calls))
  (println "  " label " obj=" objects " reg=" regions)
  (bounded? objects (string label " objects"))
  (bounded? regions (string label " regions")))

(println "region-loop-pass-cell-leak over " calls " calls:")
(drive "let-in-place " let-in-place 6)
(drive "var-in-place " var-in-place 6)
(drive "var-read-only" var-read-only 3)
(drive "var-escaping " var-escaping [1 2 11 21])
(drive "block-var    " block-var 3)
(drive "inner-loop   " inner-loop 8)
(drive "let-break    " let-break 3)
(drive "var-break    " var-break 3)
(drive "map-break    " map-break 4)

# A top-level loop runs once, so it is measured over its own passes.
(def passes 300)
(var top-acc 0)
(var top-i 0)
(def top-c0 (arena/count))
(while (< top-i passes)
  (var s @[top-i])
  (assign top-acc (+ top-acc ((fn [] (get s 0)))))
  (assign top-i (+ top-i 1)))
(def top-objects (- (arena/count) top-c0))
(println "  top-level     obj=" top-objects)
(bounded? top-objects "a top-level loop's objects")
