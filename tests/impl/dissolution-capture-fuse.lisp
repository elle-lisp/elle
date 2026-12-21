(elle/epoch 22)
; audited: 2026-12-20
; A capturing lambda literal fuses at every op and computes the stdlib op's value,
; and a chain of two or more capturing ops keeps the staged call order.
;
; docs/impl/dissolution.md
;
; The codegen pins — the dispatch gone, the body inline, where the capture reaches
; from — are in src/hir/typeinfer/fuse/tests/capture.rs. This file checks values,
; call order and allocation counts. The order check below is the one instrument
; that sees a capture. A shared log tells the staged order (all of the inner op,
; then all of the outer) from the interleaved one a fused loop would run.
;
; The un-fused oracle is a named function that comes through `opaque`. No
; compile can see which function the `map` calls, so it stays a stdlib call.

(include-file "opaque/value.lisp")

(defn allocs [thunk]
  (let [before (arena/total-allocs)]
    (thunk)
    (- (arena/total-allocs) before)))

(defn oracle-r-mul3 [x]
  (* x 3))
(def r-mul3 (opaque oracle-r-mul3))

(def nums [0 1 2 3 4 5 6 7 8 9])

; ── every op fuses a capture, and computes the stdlib value ────────────
(assert (= (let [m 3]
             (map (fn [x] (* x m)) [1 2 3])) [3 6 9])
        "a capturing map transform")
(assert (= (let [k 2]
             (filter (fn [x] (> x k)) [1 2 3 4])) [3 4])
        "a capturing filter predicate")
(assert (= (let [k 10]
             (fold (fn [a x] (+ a (* x k))) 0 [1 2 3])) 60)
        "a capturing fold combinator")
(assert (= (let [k 2]
             (count (fn [x] (> x k)) [1 2 3 4])) 2)
        "a capturing count predicate")
(assert (= (let [k 2]
             (any? (fn [x] (> x k)) [1 2 3])) true) "a capturing any? predicate")
(assert (= (let [k 9]
             (all? (fn [x] (< x k)) [1 2 3])) true) "a capturing all? predicate")
(assert (= (let [k 2]
             (find (fn [x] (> x k)) [1 2 3 4])) 3) "a capturing find predicate")
(assert (= (let [k 2]
             (find-index (fn [x] (> x k)) [1 2 3 4])) 2)
        "a capturing find-index predicate")
(assert (= (->list (let [k 3]
                     (take-while (fn [x] (< x k)) [1 2 3 4]))) (list 1 2))
        "a capturing take-while predicate")
(assert (= (->list (let [k 3]
                     (drop-while (fn [x] (< x k)) [1 2 3 4]))) (list 3 4))
        "a capturing drop-while predicate")
(assert (= (->list (let [k 10]
                     (map-indexed (fn [i x] (+ (* i k) x)) [7 8]))) (list 7 18))
        "a capturing map-indexed function")
(assert (= (->list (let [k 5]
                     (mapcat (fn [x] [x k]) [1 2]))) (list 1 5 2 5))
        "a capturing mapcat function")

; A capture reaching two function levels out fuses: the inner lambda's capture
; propagates to the enclosing function's own capture list, so the spliced read
; resolves from there.
(assert (= (let [k 4]
             ((fn [] (map (fn [x] (+ x k)) [1 2])))) [5 6])
        "a capture from two function levels out")

; A capture reaching a lambda PARAMETER of the enclosing function fuses the same way
; — a parameter is a slot that function holds, exactly as a local is.
(defn scale-all [factor]
  (map (fn [x] (* x factor)) [1 2 3]))
(assert (= (scale-all 3) [3 6 9])
        "a capture of the enclosing function's parameter")

; ── a MUTABLE capture is read live, per element ────────────────────────
; The capture cells the binding, and the spliced read unwraps that cell exactly as
; every other read of it does. So a value the body itself assigns is visible to the
; next element, as it is through the closure.
(assert (= (let [@run 0]
             (map (fn [x]
                    (assign run (+ run x))
                    run) [1 2 3])) [1 3 6])
        "a mutable capture accumulates across the fused walk")

; ── a capture of the MUTABLE base itself ───────────────────────────────
; A lone `map` over a mutable `@array` fuses, and its stdlib arm reads `coll` and
; its length live. The fused loop does exactly that, so a body that mutates the base
; through a capture of its own binding computes the same value: each element the
; body pushes is visited too, until the bound stops the pushes.
(assert (= (->list (let [xs @[1 2 3]]
                     (map (fn [x]
                            (when (< (length xs) 5) (push xs 9))
                            x) xs))) (list 1 2 3 9 9))
        "a capture of the mutable base reads it and its length live")

; ── the composition gate: a capture keeps the staged order ─────────────
; The two lambdas share `log`, so the ORDER of their calls is observable. The staged
; form runs the whole inner op, then the whole outer one; a fused loop would
; interleave them. The chain must decline, and the recursion still fuses the inner
; run — which changes no order, the inner op's own calls staying left to right.
(assert (= (->list (let [log @[]]
                     (map (fn [y]
                            (push log :g)
                            y)
                          (map (fn [x]
                                 (push log :f)
                                 x) [1 2]))
                     log)) (list :f :f :g :g))
        "a capturing composition keeps the staged order (fused would interleave)")

; A LONE op has no sibling to interleave with, so it is admitted — and its own calls
; run left to right, exactly as the stdlib op's do.
(assert (= (->list (let [log @[]]
                     (map (fn [x]
                            (push log x)
                            x) [1 2 3])
                     log)) (list 1 2 3))
        "a lone capturing op visits the elements in walk order")

; The terminal counts as an op, so a capturing predicate over a prefix is a chain of
; two and declines the same way. The value is the stdlib op's either way.
(assert (= (let [k 3]
             (count (fn [y] (> y k)) (map (fn [x] (* x 2)) [1 2 3]))) 2)
        "a capturing terminal over a prefix declines and still counts")

; ── a call of the binding being defined ────────────────────────────────
; The element function reads the binding its `def` makes, not itself
; (docs/bindings.md). That binding holds nil until `map` returns, so the call
; raises. The counter-factual: the read named the executing element function,
; which fusion would remove, so the map re-entered it and returned [1 1 1].
(defn selfref []
  (def xs (map (fn [x] (if (< x 2) x (xs 1))) [1 2 3]))
  xs)
(let [[ok? err] (protect (selfref))]
  (assert (not ok?) "a call of the binding being defined raises")
  (assert (= :type-error (get err :error))))

; ── Realization: the capture's own closure is gone ─────────────────────
; A capturing lambda mints a closure per evaluation and is called once per element;
; fused, it mints neither. `arena/total-allocs` counts every object ever minted,
; and a call mints none, so the count pins that the fused loop mints exactly what
; the stdlib arm mints, the result array: the arm's own `<` and `+` calls graft
; to their ops.
; The counter-factual: with those wrapper calls kept as calls, the arm minted a
; rest list per element for each, and that read as the cost of the call.
(def cap-fused
  (allocs (fn []
            (let [m 3]
              (map (fn [x] (* x m)) nums)))))
(def cap-unfused (allocs (fn [] (map r-mul3 nums))))
(assert (= (let [m 3]
             (map (fn [x] (* x m)) nums)) (map r-mul3 nums))
        "fused capturing map and the un-fused oracle compute the same value")
(assert (= cap-fused cap-unfused)
        (string "a fused capturing map must mint what the stdlib arm mints: "
                cap-fused " vs " cap-unfused))

; And it fuses to the SAME cost as the global-only form: the capture itself buys
; nothing back, which is the whole claim — the splice needs no machinery.
(def plain-fused (allocs (fn [] (map (fn [x] (* x 3)) nums))))
(assert (= cap-fused plain-fused)
        (string "a capturing map fuses identically to a global-only one: "
                cap-fused " vs " plain-fused))

(println "dissolution-capture-fuse: ok (" cap-fused " objects either way)")
