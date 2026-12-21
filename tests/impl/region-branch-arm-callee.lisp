(elle/epoch 22)
; audited: 2026-12-20
; A callee an exiting arm tail-calls is released once on every path, and the value it returns outlives that release.
; docs/impl/region/window.md
; docs/impl/region/relocate.md
;
; The window anchors a callee's region at the merge, and each tail call that
; names it records the release for the deferred callee channel. A struct callee
; runs on the native path, which falls through to the anchored release. A
; closure callee replaces the frame, and the new activation runs the release
; once the callee completes.
;
; The counter-factual: with the release left in one arm, each call that takes
; another arm strands the callee's region and everything its free cascade
; reclaims.
;
; The sidecar turns the graft off, so each subject stays a call, and its flags
; come through `opaque`, so no fold decides a branch. A per-call leak reads at
; least `window` objects and a one-off reads about 0. The sidecar's guardfree
; turns an early release on any path into a fault, and each row reads the value
; its callee returned. Each string ends in the 10 bytes `-heap-elem`, so it runs
; over 8 bytes: a shorter string lives in its value, and a read of it derefs
; nothing (docs/impl/inline.md).

(def window 2000)

(include-file "gauge/window.lisp")
(include-file "opaque/value.lisp")

; ── subjects ─────────────────────────────────────────────────────────

; The else arm tail-calls `go`, a closure the body builds; the then arm falls
; through.
(defn bound-callee [t]
  (letrec [go (fn [a b] a)]
    (if (%eq t 0) 0 (go t 1))))

; Both arms tail-call the parameter `b`.
(defn both-callee [b t]
  (if (%eq t 0) (b :a) (b :b)))

(def zero (opaque 0))
(def one (opaque 1))

(defn fresh-struct []
  {:a (string "x" 1 "-heap-elem") :b (string "yy" 1 "-heap-elem")})

(defn fresh-closure []
  (let [s (list (string "x" 1 "-heap-elem") 1)]
    (fn [k] s)))

(def rows
  [["bound-callee exit   " (fn [] (bound-callee one))]
   ["bound-callee fall   " (fn [] (bound-callee zero))]
   ["struct callee then  " (fn [] (length (both-callee (fresh-struct) zero)))]
   ["struct callee else  " (fn [] (length (both-callee (fresh-struct) one)))]
   ["closure callee then "
    (fn [] (length (first (both-callee (fresh-closure) zero))))]
   ["closure callee else "
    (fn [] (length (first (both-callee (fresh-closure) one))))]])

(println "region-branch-arm-callee over " window " calls:")
(each row in rows
  (let [d (measure (get row 1) 100 window)]
    (println "  " (get row 0) " " d)
    (assert (< d 100) (string (get row 0) " leaks per call, delta=" d))))

; Value preservation: each arm still answers what its callee returns.
(assert (= (bound-callee one) 1) "the tail-called closure's result")
(assert (= (bound-callee zero) 0) "the fall-through arm's result")
(assert (= (both-callee {:a "x-heap-elem" :b "yy-heap-elem"} zero) "x-heap-elem")
        "the struct callee, then")
(assert (= (both-callee {:a "x-heap-elem" :b "yy-heap-elem"} one) "yy-heap-elem")
        "the struct callee, else")
(assert (= (both-callee (fn [k] k) zero) :a) "the closure callee, then")
(assert (= (both-callee (fn [k] k) one) :b) "the closure callee, else")

(println "region-branch-arm-callee: ok")
