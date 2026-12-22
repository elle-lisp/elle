(elle/epoch 22)
; audited: 2026-12-20
; std/check: the arrays of distinct values and the sets that `unique` and `set-of` make, and how each shrinks.
; docs/stdlib/check/data.md
;
; The counter-factual: a `unique` that skips each array that drew a repeat
; makes the values a `unique` that drops the repeat makes, so a test of the
; values alone passes on both. The run of a `unique` with no :min here counts
; its skips.

(def check ((import "std/check")))
(include-file "check/parts.lisp")

(def digit (check:int 0 9))
(def wide (check:int 0 1000))

(defn replayed [choices g]
  "The value G makes from a replay of CHOICES."
  (g ((source:replay choices) :draw)))

; ── unique ────────────────────────────────────────────────────────────
(assert (= [[]] (check:enumerate (check:unique digit 3) 0))
        "unique: the empty array")
(assert (= [[] [0] [1] [0]] (check:enumerate (check:unique digit 3) 2))
        "unique keeps one of two equal values")
(assert (= [] (check:enumerate (check:unique digit 3 :min 2) 0))
        "unique with :min 2: the case of choice 0 holds one value, and skips")
(assert (= [[0 1] [1 0]] (check:enumerate (check:unique digit 3 :min 2) 1))
        "unique with :min skips a case that keeps fewer values")

(let [v (replayed [3 0 1 2] (check:unique (check:element [1 1.0 2]) 3))]
  (assert (= 2 (length v)) "a set holds 1 and 1.0 as one, so unique does")
  (assert (int? (get v 0)) "and unique keeps the first of them"))

(let [r (check:run (check:unique (check:int 0 3) 8)
                   (fn [xs]
                     (and (<= (length xs) 4)
                          (= (length xs) (length (apply set xs))))) :depth 0
                   :trials 50)]
  (assert (r :passed) "no two values of a unique array are equal")
  (assert (= 0 (r :skipped)) "and a unique with no :min never skips"))

(let [r (check:run (check:unique (check:bool) 3 :min 3) (fn [_] true) :trials 5)]
  (assert (= :check-gave-up (get (r :error) :error))
          "three distinct bools never exist, so the run gives up"))

(each seed in (range 5)
  (let [r (check:run (check:unique wide 6) (fn [xs] (< (length xs) 3)) :depth 0
                     :seed seed)]
    (assert (= [0 1 2] (r :value))
            (string "seed " seed
                    ": unique shrinks to the simplest distinct values"))
    (assert (= [3 0 1 2] (r :choices)) "three draws, each one more")))

; ── set-of ────────────────────────────────────────────────────────────
(assert (= [||] (check:enumerate (check:set-of digit 3) 0))
        "set-of: the empty set")
(assert (= [|| |0| |1| |0|] (check:enumerate (check:set-of digit 3) 2))
        "set-of makes the set of the values unique keeps")
(each s in (check:sample (check:set-of (check:int 0 2) 3 :min 2) :seed 2
                         :count 20)
  (assert (and (set? s) (<= 2 (length s)) (<= (length s) 3))
          "a sampled set keeps its size from :min to max"))

(each seed in (range 5)
  (let [r (check:run (check:set-of wide 5) (fn [s] (< (length s) 2)) :depth 0
                     :seed seed)]
    (assert (= |0 1| (r :value))
            (string "seed " seed ": a set shrinks to its simplest members"))
    (assert (= [2 0 1] (r :choices)) "two draws")))

(println "check-distinct: all tests passed")
