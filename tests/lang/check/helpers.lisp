(elle/epoch 22)
; audited: 2026-12-23
; What the std/check test files share: the error a call raises, how often a sample holds a value, and the stored cases of a run.
; docs/stdlib/check.md
; docs/stdlib/check/store.md
; tests/lang/overview.md

(defn raises [f]
  "The error F raises when called."
  (let [[ok? err] (protect (f))]
    (assert (not ok?) "the call raises")
    err))

(defn hits? [xs v]
  "Whether V is among XS."
  (any? (fn [x] (= x v)) xs))

(defn count-of [xs v]
  "How many of XS are V."
  (fold (fn [n x] (if (= x v) (+ n 1) n)) 0 xs))

(defn key-of [f]
  "The key of the property F: its origin, as file:line:col."
  (let [at (meta/origin f)]
    (string (at :file) ":" (at :line) ":" (at :col))))

(defn stored [& cases]
  "Hand std/check CASES, each a [key choices] pair."
  (vm/config-set :check-cases (json/serialize
                                (map (fn [[k cs]] {:origin k :choices cs}) cases))))
