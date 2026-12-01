(elle/epoch 20)
# audited: 2026-12-01
# A mutable local a closure built in a loop captures survives every pass, whichever cell holds it.
# docs/impl/region/cells.md
#
# The sidecar arms guardfree, so a read of the freed cell faults.
#
## The trap: a binding bound OUTSIDE the loop is a `populate_env` env cell,
## minted once per activation. Its last use is the in-loop capture, so a
## release anchored there fires on every pass. For a closure called in place,
## each pass then nets the box -1: the capture's incref +1, the closure's free
## cascade -1, the release -1. The box is freed at the end of pass 1, and pass 2
## reads a freed and recycled cell. That read is a deref tag mismatch under the
## plain VM, and a cascade free under `--trace=guardfree`. So an env cell's
## release moves to the OUTERMOST enclosing While/Loop node, which the lowerer
## emits after the loop. Sections 4 and 5 hold that shape.
##
## A binding the loop binds takes a compiled cell instead, minted on each pass
## and released on each pass. Sections 1 to 3 hold that shape: a release must
## follow every read of the pass's cell, and never reach a later pass's cell.
##
## The capture analogue NOTE in tests/impl/nested-loop-inner-invariant.lisp
## points here. Both single-loop and nested-loop shapes are covered.

## ── 1. single loop: mutable captured local, closure called in place ──────
## Minimal repro. `s` is `let [@s …]`, captured by `cl`, `cl` called and
## dropped within the pass. A release that frees the pass's cell before `cl`
## reads it faults.
(defn single []
  (def @acc 0)
  (def @i 0)
  (while (%lt i 3)
    (let [@s @[10 20 30]]
      (let [cl (fn [] (get s 0))]
        (assign acc (+ acc (cl)))))
    (assign i (%add i 1)))
  acc)
(assert (= (single) 30)
        (concat "single-loop capture cell: expected 30, got " (string (single))))
(println "  1. single-loop mutable captured local survived: ok")

## ── 2. nested loops: binding bound BETWEEN the two loops ──────────────────
## `s` is bound inside the OUTER loop, captured by a lambda built in the
## INNER loop. Its cell is minted on each outer pass, so its release belongs
## after the inner loop; an in-inner-loop release would fire (outer×inner) times.
(defn nested []
  (def @oi 0)
  (def @acc 0)
  (while (%lt oi 2)
    (let [@s @[10 20 30]
          @ii 0]
      (while (%lt ii 3)
        (let [cl (fn [] (get s 0))]
          (assign acc (+ acc (cl))))
        (assign ii (%add ii 1))))
    (assign oi (%add oi 1)))
  acc)  ## 2 outer × 3 inner × (get s 0)=10  =  60
(assert (= (nested) 60)
        (concat "nested-loop capture cell: expected 60, got " (string (nested))))
(println "  2. nested-loop capture cell survived: ok")

## ── 3. closure reads the CURRENT iteration's content ────────────────────
## Each pass mints a cell of its own, so the closure must read the content of
## its own pass. Vary the value per pass to prove the content tracks each new
## binding.
(defn varying []
  (def @acc 0)
  (def @i 1)
  (while (%lt i 4)
    (let [@s @[i]]
      (let [cl (fn [] (get s 0))]
        (assign acc (+ acc (cl)))))  ## adds 1, then 2, then 3
    (assign i (%add i 1)))
  acc)
(assert (= (varying) 6)
        (concat "varying-content capture cell: expected 6, got "
                (string (varying))))
(println "  3. capture cell content tracks each iteration's binding: ok")

## ── 4. the per-arm compensating release, hoisted past the arm's loop ─────
## The same once-per-activation rule, on the other route to a release.
##
## When a cell's `decref_point` lands inside one arm of a branch, the arms
## that do not hold it get a compensating release of their own. For an env
## cell, that release lands after the arm's last use of the binding. Where the arm's use sits
## in a LOOP, that last use is a per-iteration point, so the compensating
## release frees the once-per-activation box on iteration 1 and the next
## iteration reads a recycled cell.
##
## The ingredients: two arms whose bodies both loop over a closure that
## captures the cell, and a reassign between two such branches. Without the
## reassign, or with only one arm using the cell, the release lands outside
## the arms and neither route fires. The counter-factual is section 1's:
## a release that is per-iteration reads a freed cell, and `get` on the
## freed box reports `nil` rather than the array.
##
## `each` is the shape this reaches in ordinary code, because it splices its
## body into one arm per sequence type. So the direct form is written out
## here, and the macro is exercised beside it.
(defn arm-loops [k]
  (def @cell @[1])
  (def @acc 0)
  (if (= k :a)
    (let [@i 0]
      (while (%lt i 4)
        (let [cl (fn [] (get cell 0))]
          (assign acc (+ acc (cl))))
        (assign i (%add i 1))))
    (let [@i2 0]
      (while (%lt i2 4)
        (let [cl (fn [] (get cell 0))]
          (assign acc (+ acc (cl))))
        (assign i2 (%add i2 1)))))
  (assign cell @[10])
  (if (= k :a)
    (let [@j 0]
      (while (%lt j 4)
        (let [cl (fn [] (get cell 0))]
          (assign acc (+ acc (cl))))
        (assign j (%add j 1))))
    (let [@j2 0]
      (while (%lt j2 4)
        (let [cl (fn [] (get cell 0))]
          (assign acc (+ acc (cl))))
        (assign j2 (%add j2 1)))))
  acc)  ## 4 × 1 + 4 × 10 = 44, whichever arm runs
(assert (= (arm-loops :a) 44)
        (concat "arm-loop capture cell (first arm): expected 44, got "
                (string (arm-loops :a))))
(assert (= (arm-loops :b) 44)
        (concat "arm-loop capture cell (second arm): expected 44, got "
                (string (arm-loops :b))))
(println "  4. per-arm capture-cell release fires once per activation: ok")

## ── 5. the same shape through `each` ─────────────────────────────────────
(defn each-loops [n]
  (def @cell @[1])
  (def @acc 0)
  (each _ in (range 0 n)
    (let [cl (fn [] (get cell 0))]
      (assign acc (+ acc (cl)))))
  (assign cell @[10])
  (each _ in (range 0 n)
    (let [cl (fn [] (get cell 0))]
      (assign acc (+ acc (cl)))))
  acc)
(assert (= (each-loops 4) 44)
        (concat "each-loop capture cell: expected 44, got "
                (string (each-loops 4))))
(println "  5. capture cell survives an `each` body that captures it: ok")

## ── 6. a break that carries a read of the pass's cell ──────────────────
## The break's point copies the release of the cell its pass minted, except
## for a cell the break's value reads. The value borrows the cell's content.
## A copy that freed the cell would free that content under `got`, and the
## read after the block faults.
(defn carried []
  (var n 0)
  (def got
    (forever
      (let [@s @[n]]
        ((fn [] (assign s @[(+ 1 (get s 0))])))
        (assign n (+ n 1))
        (when (> n 2) (break s)))))
  (get got 0))
(assert (= (carried) 3)
        (concat "break-carried cell read: expected 3, got " (string (carried))))
(println "  6. a break that carries a read of the pass's cell survives: ok")

(println "region-capture-cell-loop-uaf: all tests passed")
