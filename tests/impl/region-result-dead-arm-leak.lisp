(elle/epoch 22)
; audited: 2026-12-20
; A closure one arm hands to the branch's result is released on entry to each arm that never names it.
; docs/impl/region/compensate.md
;
; `k` captures `x`, and the branch hands `k` to `r` on one arm alone. Every
; later use of `k` reads `r`, so `k`'s release sits at `r`'s last use. Where
; that use is a tail call, the release lands past the `TailCall`, and the call
; defers the release of the callee's own region alone. An arm that never
; names `k` releases it on entry instead.
;
; The counter-factual: without the head release, each call that takes a dead
; arm behind the tail call strands `k`'s closure and the array it captures.
;
; The sidecar turns the graft off, so each subject stays a call, and its flags
; come through `opaque`, so no fold decides a branch. A per-call leak reads at
; least `window` objects and a one-off reads about 0. The sidecar's guardfree
; turns an early release on any arm into a fault, and the fall-through rows run
; the release past the join after the head release on the same path.

(def window 2000)

(include-file "gauge/window.lisp")
(include-file "opaque/value.lisp")

; ── subjects ─────────────────────────────────────────────────────────

(defn tail-if [c]
  (def x @[1])
  (def k (fn [] (length x)))
  (def r (if c k (fn [] 0)))
  (length x)
  (r))

(defn fall-if [c]
  (def x @[1])
  (def k (fn [] (length x)))
  (def r (if c k (fn [] 0)))
  (def v (r))
  (+ v 1))

(defn tail-match [t]
  (def x @[1 2])
  (def k (fn [] (length x)))
  (def r
    (match t
      :hand k
      :one (fn [] 1)
      _ (fn [] 2)))
  (r))

(defn returned [c]
  (def x @[1 2 3])
  (def k (fn [] (length x)))
  (def r (if c k (fn [] 0)))
  r)

(def yes (opaque true))
(def no (opaque false))
(def hand (opaque :hand))
(def one (opaque :one))
(def other (opaque :other))

(def rows
  [["tail-if dead       " (fn [] (tail-if no))]
   ["tail-if handed     " (fn [] (tail-if yes))]
   ["fall-if dead       " (fn [] (fall-if no))]
   ["fall-if handed     " (fn [] (fall-if yes))]
   ["tail-match one     " (fn [] (tail-match one))]
   ["tail-match other   " (fn [] (tail-match other))]
   ["tail-match handed  " (fn [] (tail-match hand))]
   ["returned dead      " (fn [] ((returned no)))]
   ["returned handed    " (fn [] ((returned yes)))]])

(println "region-result-dead-arm-leak over " window " calls:")
(each row in rows
  (let [d (measure (get row 1) 100 window)]
    (println "  " (get row 0) " " d)
    (assert (< d 100) (string (get row 0) " leaks per call, delta=" d))))

; Value preservation: each arm still calls what it hands on.
(assert (= (tail-if yes) 1) "the handed closure reads its capture")
(assert (= (tail-if no) 0) "the dead arm's closure")
(assert (= (fall-if yes) 2) "the handed closure past the join")
(assert (= (fall-if no) 1) "the dead arm's closure past the join")
(assert (= (tail-match hand) 2) "the handed match arm")
(assert (= (tail-match one) 1) "the first dead match arm")
(assert (= (tail-match other) 2) "the wildcard match arm")
(assert (= ((returned yes)) 3) "the returned closure reads its capture")
(assert (= ((returned no)) 0) "the dead arm's returned closure")

(println "region-result-dead-arm-leak: ok")
