(elle/epoch 22)
; audited: 2026-12-20
; A value a loop makes and a break carries out is released on each pass that loops on, and once more past the block.
; docs/impl/region/breakloop.md
;
; Each subject makes a string per pass and breaks with the string of pass `m`.
; Every pass before it loops on. One release past the block reaches only the
; carried string, so each pass that loops on strands its region. Each string
; starts with the 10 bytes `heap-elem-`, so it runs over 8 bytes: a shorter
; string lives in its value and takes no region (docs/impl/inline.md).
;
; The counter-factual: with the transfer pin alone, `(carried 5)` strands 5
; regions per call, and a window of calls reads 5 times the window.
;
; The sidecar turns the graft off, so each subject stays a call, and the counts
; they take come through `opaque`, so no fold decides a branch. The sidecar's
; guardfree turns an early release on any path into a fault.

(def window 2000)

(include-file "gauge/window.lisp")
(include-file "opaque/value.lisp")

; ── subjects ─────────────────────────────────────────────────────────

(defn carried [m]
  (var k 0)
  (forever
    (let [b (string "heap-elem-" (string/repeat "x" (inc k)))]
      (when (>= k m) (break b)))
    (assign k (inc k))))

(defn while-carried [m]
  (var k 0)
  (block (while true
           (let [b (string "heap-elem-" (string/repeat "x" (inc k)))]
             (when (>= k m) (break b)))
           (assign k (inc k)))))

(defn bound-carried [m]
  (var k 0)
  (let [r (forever
            (let [b (string "heap-elem-" (string/repeat "x" (inc k)))]
              (when (>= k m) (break b)))
            (assign k (inc k)))]
    (length r)))

(defn used-after [m]
  (var k 0)
  (forever
    (let [b (string "heap-elem-" (string/repeat "x" (inc k)))]
      (when (>= k m) (break b))
      (length b))
    (assign k (inc k))))

(defn immediate [m]
  (var k 0)
  (forever
    (let [b (string "heap-elem-" (string/repeat "x" (inc k)))]
      (when (>= k m) (break k)))
    (assign k (inc k))))

(def five (opaque 5))
(def zero (opaque 0))

(def rows
  [["forever, 5 passes loop on " (fn [] (carried five))]
   ["while, 5 passes loop on   " (fn [] (while-carried five))]
   ["bound to a name           " (fn [] (bound-carried five))]
   ["used after the branch     " (fn [] (used-after five))]
   ["control: first pass breaks" (fn [] (carried zero))]
   ["control: breaks an integer" (fn [] (immediate five))]])

(println "region-break-loop-carry over " window " calls:")
(each row in rows
  (let [d (measure-regions (get row 1) 100 window)]
    (println "  " (get row 0) " " d)
    (assert (< d 100) (string (get row 0) " strands regions, delta=" d))))

; Value preservation: the break carries the value of the pass that broke.
(assert (= (carried five) "heap-elem-xxxxxx") "forever carries pass 5's string")
(assert (= (while-carried five) "heap-elem-xxxxxx")
        "while carries pass 5's string")
(assert (= (bound-carried five) 16) "the bound value reads after the block")
(assert (= (used-after five) "heap-elem-xxxxxx") "a use after the branch")
(assert (= (carried zero) "heap-elem-x") "the first pass breaks")
(assert (= (immediate five) 5) "an integer carried out")

(println "region-break-loop-carry: ok")
