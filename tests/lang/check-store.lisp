(elle/epoch 22)
; audited: 2026-12-13
; std/check: check:assert replays the stored cases of its property's key before any other case.
; docs/stdlib/check/store.md
;
; The counter-factual: an assert that replayed every stored case, whatever
; its key, still fails on a case of its own key. So one test hands a case of
; another key, and asks the property to pass. Each run here tests one case of
; its own, the value 0, so only a stored case can fail it.
;
; The trap: a file's stored cases can arrive set, from the store that runs it.
; So each test sets the text it needs first.

(def check ((import "std/check")))

(include-file "check/helpers.lisp")

(def digit (check:int 0 99))
(defn below-50 [n]
  (< n 50))

(defn key-of [f]
  "The key of the property F: its origin, as file:line:col."
  (let [at (meta/origin f)]
    (string (at :file) ":" (at :line) ":" (at :col))))

(defn stored [& cases]
  "Hand std/check CASES, each a [key choices] pair."
  (vm/config-set :check-cases (json/serialize
                                (map (fn [[k cs]] {:origin k :choices cs}) cases))))

(defn asserted [prop & opts]
  "What check:assert answers for PROP on one case of its own, or the error it
   raises."
  (get (protect (check:assert digit prop :depth 0 :trials 0 ...opts)) 1))

; ── the replay ────────────────────────────────────────────────────────
(stored [(key-of below-50) [70]])
(let [err (asserted below-50)]
  (assert (= :failed-assertion (err :error)) "a stored case of the key fails")
  (assert (= [50] (err :choices)) "and it shrinks")
  (assert (string/contains? (err :message) "from a stored case")
          "the message says where the case came from"))

(stored ["x.lisp:1:1" [70]])
(assert (= true (asserted below-50)) "a case of another key is not replayed")

(stored [(key-of below-50) [10]] [(key-of below-50) [80]])
(assert (= [50] (get (asserted below-50) :choices))
        "each stored case replays in order, past one that passes")

(stored [(key-of below-50) [10]])
(assert (= true (asserted below-50))
        "when every stored case passes, the run goes on")

(stored [(key-of below-50) [70]])
(assert (= true (asserted below-50 :choices [3]))
        "a call that gives :choices replays no stored case")
(assert (get (check:run digit below-50 :depth 0 :trials 0) :passed)
        "and check:run replays none")

; ── the key ───────────────────────────────────────────────────────────
(defn below [k]
  (fn [n] (< n k)))
(assert (= (key-of (below 50)) (key-of (below 30)))
        "two properties one function makes share a key")
(stored [(key-of (below 50)) [70]])
(assert (= [30] (get (asserted (below 30)) :choices))
        "and each replays the cases of both")

(stored ["x.lisp:1:1" [1]])
(assert (= true (asserted even?))
        "a native property has no key, and replays none")

(vm/config-set :check-cases nil)
(assert (= true (asserted below-50)) "no text, no stored case")

(println "check-store: all tests passed")
