(elle/epoch 22)
; audited: 2026-12-21
; A spliced tail call hands the new activation the callee's release and a letrec's merged arena, as a plain tail call does.
; docs/impl/region/mechanism.md
; docs/impl/region/relocate.md
; docs/impl/region/cycletail.md
;
; Two releases stay past a frame-replacing tail call: the callee's own region,
; and the arena a letrec body strands when it tail-calls outside its cycle.
; Each needs the channel that hands it to the new activation. The
; counter-factual is a `TailCallArrayMut` that carries neither: each subject
; below then strands one region, or one reference, per call.
;
; The trap: a callee read out of a container lives as long as the program, so
; a stranded reference to it moves no region count. Its gauge is the count of
; its own region, beside a live-growth shape that proves that count can move.
; region-splice-args.lisp gauges the args array and the sources a splice reads.

(def window 400)

(def shared (string "subject"))

(include-file "gauge/window.lisp")

(defn take-one [x]
  (length x))
(def holder {:take take-one})
(var opaque (fn [x] x))
(def sink @[])

; subjects ─────────────────────────────────────────────────────────────────────

; (a) a closure the body builds, tail-called through a splice. Its region dies
; at the call, and the frame replacement strands that release.
(defn a-local-closure []
  (let [f (fn [x] (length x))]
    (f ...[shared])))

; (b) a letrec whose closures call each other, and whose body tail-calls a
; closure outside the cycle through a splice. The merge puts the cycle in one
; arena, and the frame replacement strands the arena's release. The callee is a
; `var`: an expression callee refuses the merge, splice or not.
(defn b-cycle-arena []
  (letrec [ev (fn [m] (if (%lt m 1) :even (od (%sub m 1))))
           od (fn [m] (if (%lt m 1) :odd (ev (%sub m 1))))]
    (opaque (ev 3) ...[])))

; (c) a closure read out of a struct, tail-called through a splice inside an
; inner closure. `get` hands the frame a counted reference to the callee, and
; the frame replacement strands it.
(defn c-field-callee []
  ((fn [] ((get holder :take) ...[shared]))))

; controls ─────────────────────────────────────────────────────────────────────

; (d) the letrec of (b) with a plain tail call: the rate (b) must reach.
(defn d-cycle-plain []
  (letrec [ev (fn [m] (if (%lt m 1) :even (od (%sub m 1))))
           od (fn [m] (if (%lt m 1) :odd (ev (%sub m 1))))]
    (opaque (ev 3))))

; (e) the callee of (c) with no splice: the count (c) must reach.
(defn e-field-plain []
  ((fn [] ((get holder :take) shared))))

; (f) one reference to the callee kept per call: the live growth.
(defn f-callee-growth []
  (push sink take-one))

(defn callee-count []
  "The count of the region that holds `take-one`."
  (let [id (arena/region-of take-one)]
    (get (first (filter (fn [r] (= (get r :id) id)) (arena/region-info))) :rc)))

; measurement ──────────────────────────────────────────────────────────────────

(def d-a (measure-regions a-local-closure 20 window))
(def d-b (measure-regions b-cycle-arena 20 window))
(def d-c (window-delta callee-count c-field-callee 20 window))
(def d-d (measure-regions d-cycle-plain 20 window))
(def d-e (window-delta callee-count e-field-plain 20 window))
(def d-f (window-delta callee-count f-callee-growth 20 window))

(println "region-splice-tail-release over " window " calls:")
(println "  a local-closure  " d-a " regions")
(println "  b cycle-arena    " d-b " regions")
(println "  c field-callee   " d-c " callee count")
(println "  d cycle-plain    " d-d " regions (control)")
(println "  e field-plain    " d-e " callee count (control)")
(println "  f callee-growth  " d-f " callee count (live growth)")

(def bounded (bounded-by 40))
(bounded d-d "control: a plain tail call out of a letrec cycle")
(bounded d-e "control: a plain tail call to a callee read out of a struct")
(assert (> d-f (- window 40))
        (string "live growth: the callee count must move, delta=" d-f))

(bounded d-a "a spliced tail call to a closure the body builds")
(bounded d-b "a letrec body's spliced tail call, by its merged arena,")
(bounded d-c
         "a spliced tail call to a callee read out of a struct, by its count,")

(println "region-splice-tail-release: ok")
