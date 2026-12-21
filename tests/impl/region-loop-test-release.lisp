(elle/epoch 22)
; audited: 2026-12-20
; What a loop's test makes is released on each pass, not once past the loop.
; docs/impl/region/lastuse.md
;
; Each subject's test makes or reads a value with a region on every pass, and
; the caller hands each call a fresh argument. A release past the test's branch
; runs on the loop's exit path alone, so each pass that loops on strands one
; region.
;
; The counter-factual: with the branch's node as the test's last use,
; `element-test` strands the argument's region once per call, and the window
; reads one region per call.
;
; The sidecar turns the graft off, so each subject stays a call, and the values
; the tests read come through `opaque`, so no fold decides one. The sidecar's
; guardfree turns an early release on any path into a fault.

(def window 2000)

(include-file "gauge/window.lisp")
(include-file "opaque/value.lisp")

(def kept "x")
(def yes (opaque true))

; ── subjects ─────────────────────────────────────────────────────────

(defn element-test [gs x]
  (var k 0)
  (while (= (gs k) x) (assign k (inc k)))
  k)

(defn bound-element-test [gs x]
  (var k 0)
  (while (let [e (gs k)]
           (if yes (= e x) (= e "y")))
    (assign k (inc k)))
  k)

(defn made-in-test [n]
  (var k 0)
  (while (and (< k n) [kept k]) (assign k (inc k)))
  k)

(defn handed-on-by-if [n]
  (var k 0)
  (while (if (< k n) [kept k] nil) (assign k (inc k)))
  k)

(defn literal-test [gs x]
  (var k 0)
  (while (= (gs k) "-") (assign k (inc k)))
  k)

(def dashes (opaque "--x"))
(def three (opaque 3))

(def rows
  [["(= (gs k) x)              " (fn [] (element-test (->array dashes) "-"))]
   ["a let in the test         "
    (fn [] (bound-element-test (->array dashes) "-"))]
   ["an array the test makes   " (fn [] (made-in-test three))]
   ["an if hands the array on  " (fn [] (handed-on-by-if three))]
   ["control: (= (gs k) \"-\")   " (fn [] (literal-test (->array dashes) "-"))]])

(println "region-loop-test-release over " window " calls:")
(each row in rows
  (let [d (measure-regions (get row 1) 100 window)]
    (println "  " (get row 0) " " d)
    (assert (< d 100) (string (get row 0) " strands regions, delta=" d))))

; Value preservation: each loop stops where its test turns false.
(assert (= (element-test (->array dashes) "-") 2) "two dashes match")
(assert (= (bound-element-test (->array dashes) "-") 2)
        "two dashes match through a let")
(assert (= (made-in-test three) 3) "three passes make an array")
(assert (= (handed-on-by-if three) 3) "three passes hand an array on")
(assert (= (literal-test (->array dashes) "-") 2) "two dashes match a literal")

(println "region-loop-test-release: ok")
