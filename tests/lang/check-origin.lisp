(elle/epoch 22)
; audited: 2026-12-25
; std/check: :origin names where the first failing case of a run came from, in the result and in the error of check:assert.
; docs/stdlib/check.md
;
; The counter-factual: a run that named its phases by their place would call
; an example a stored case when no stored case ran before it. So one test
; fails an example with no stored case, and one a stored case beside an
; example that fails too.
;
; The trap: a file's stored cases can arrive set, from the store that runs it.
; So the tests of check:assert set the text they need first.

(def check ((import "std/check")))

(include-file "check/helpers.lisp")

(def digit (check:int 0 99))
(defn below-50 [n]
  (< n 50))

(defn origin-of [& opts]
  "The :origin of the run of below-50 on a digit."
  (get (check:run digit below-50 ...opts) :origin))

; ── the result of check:run ───────────────────────────────────────────
(assert (= :choices (origin-of :choices [70])) "the case of :choices")
(assert (= :example (origin-of :examples [70])) "an example")
(assert (= :enumeration (origin-of :depth 60 :trials 0)) "an enumerated case")
(assert (= :random (origin-of :depth 0)) "a random case")
(assert (= :pairs (get (check:run (check:tuple digit digit)
                                  (fn [p] (not (= p [99 99]))) :depth 0) :origin))
        "a case of a pair of edges")
(assert (= :enumeration (origin-of :examples [3] :depth 60))
        "an example that passes names no later case")
(assert (= :choices (origin-of :choices [70] :examples [80]))
        ":choices runs no example")

(let [r (check:run digit below-50 :depth 0 :trials 0)]
  (assert (= [true nil] [(r :passed) (get r :origin)])
          "a run that passes has no origin"))
(let [r (check:run digit (fn [n] (check:assume false)) :trials 3)]
  (assert (= [false nil] [(r :passed) (get r :origin)])
          "and neither has a run that gives up"))

; ── the error of check:assert ─────────────────────────────────────────
(defn asserted [& opts]
  "The :origin of the error check:assert raises for below-50 on a digit."
  (get (raises (fn [] (check:assert digit below-50 ...opts))) :origin))

(vm/config-set :check-cases nil)
(assert (= :random (asserted :depth 0))
        "the error holds the origin of the result")
(assert (= :example (asserted :examples [70] :depth 0 :trials 0))
        "an example, with no stored case before it")

(stored [(key-of below-50) [80]])
(assert (= :stored (asserted :examples [70]))
        "a stored case, which runs before an example that fails too")
(assert (= :choices (asserted :choices [70])) "and :choices runs no stored case")
(vm/config-set :check-cases nil)

(println "check-origin: all tests passed")
