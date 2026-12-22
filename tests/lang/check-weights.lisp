(elle/epoch 22)
; audited: 2026-12-21
; std/check: the weights a draw names, how often a random draw answers each index, and the index a case records.
; docs/stdlib/check.md
; docs/stdlib/check/overview.md
;
; The counter-factual: a draw of the summed weights makes the same random
; cases, so a test of how often each index comes passes on it. Its
; enumeration repeats an index once per unit of its weight, and its record
; holds a choice below the sum. The tests here name the enumeration and the
; record.

(def check ((import "std/check")))
(include-file "check/parts.lisp")
(include-file "check/helpers.lisp")

(defn weighted [ws]
  "A generator of one draw that names the weights WS."
  (fn [draw] (draw ws)))

; ── the enumeration and a replay ignore weights ───────────────────────
(assert (= [0 1 2] (check:enumerate (weighted [5 1 1]) 9))
        "the enumeration answers each index once, whatever its weight")
(assert (= 2 (((source:replay [2]) :draw) [5 1 1]))
        "a replay answers its choice")
(assert (= 0 (((source:replay [3]) :draw) [5 1 1]))
        "and 0 for a choice at or past the count of weights")
(let [src (source:replay [2])]
  ((src :draw) [5 1 1])
  (let [record ((src :record))]
    (assert (= [3] (record :bounds)) "the draw's bound is the count of weights")
    (assert (= [2] (record :choices)) "and its choice is the index")))

; ── how often a random draw answers each index ────────────────────────
(let [xs (check:sample (weighted [1 9]) :seed 1 :count 1000)
      n (count-of xs 1)]
  (assert (and (<= 860 n) (<= n 940))
          (string "nine draws in ten answer the weight of 9: " n " of 1000")))

(let [xs (check:sample (weighted [1 2 5]) :seed 2 :count 1600)]
  (each [i want] in [[0 200] [1 400] [2 1000]]
    (let [n (count-of xs i)]
      (assert (and (<= (- want 70) n) (<= n (+ want 70)))
              (string "index " i " comes in proportion to its weight: " n
                      " of 1600, for " want)))))

(assert (= (check:sample (fn [draw] (draw 4)) :seed 7 :count 50)
           (check:sample (weighted [1 1 1 1]) :seed 7 :count 50))
        "weights that are all 1 draw as the bound alone does")
(assert (= [0 0 0] (check:sample (weighted [3]) :seed 5 :count 3))
        "one weight leaves one index")

; ── the choices of a random case replay it ────────────────────────────
(let [g (fn [draw] [(draw [1 6 1]) (draw 1000) (draw [2 1])])
      next-source (random:sources 3 200)
      seen @||]
  (repeat 200
    (let [src (next-source)
          v (g (src :draw))
          choices (((src :record)) :choices)]
      (add seen (get v 0))
      (assert (= v choices) "a weighted draw records the index it answered")
      (assert (= v (g ((source:replay choices) :draw)))
              "and a replay of the case's choices makes its value")))
  (assert (= |0 1 2| seen) "and the cases reach each index"))

; ── one-of takes weights ──────────────────────────────────────────────
(def letter
  (check:one-of [(check:constant :a) (check:constant :b) (check:constant :c)]
                :weights [1 1 8]))
(assert (= [:a :b :c] (check:enumerate letter 9))
        "one-of with weights enumerates as one-of does")
(let [xs (check:sample letter :seed 4 :count 1000)
      n (count-of xs :c)]
  (assert (and (<= 750 n) (<= n 850))
          (string "one-of picks by weight: " n " of 1000 are :c")))
(let [r (check:run letter (fn [_] false) :depth 0 :seed 4)]
  (assert (= [:a [0]] [(r :value) (r :choices)])
          "one-of with weights shrinks to the first generator"))
(assert (= (check:sample (check:one-of [(check:int 0 9) (check:bool)]) :seed 9
                         :count 40)
           (check:sample (check:one-of [(check:int 0 9) (check:bool)]
                                       :weights nil) :seed 9 :count 40))
        ":weights nil is no weights")

; ── refused weights ───────────────────────────────────────────────────
(def any-draw ((source:replay []) :draw))
(each [ws why] in [[[] "a draw refuses an empty array of weights"]
                   [[1 0] "and a weight of 0"] [[-1 2] "and a negative weight"]
                   [[1.5] "and a weight that is not an integer"]
                   [[(bit/shl 1 62) 1] "and weights that sum past 2^62"]
                   [[(bit/shl 1 62) (bit/shl 1 62) (bit/shl 1 62) (bit/shl 1 62)
                     (bit/shl 1 62)] "and a sum that wraps round to 2^62"]]
  (let [err (raises (fn [] (any-draw ws)))]
    (assert (= :argument-error (err :error)) why)
    (assert (string/starts-with? (err :message) "draw: expected weights")
            (string why ", in a message that names the weights"))))
(assert (= 0 (any-draw [(bit/shl 1 61) (bit/shl 1 61)]))
        "weights that sum to 2^62 are a draw")

(def two [(check:bool) (check:bool)])
(each [ws why] in [[[1] "one-of refuses one weight for two generators"]
                   [[1 2 3] "and three"] [7 "and weights that are not an array"]
                   [[1 0] "and a weight of 0"]
                   [[1 :x] "and a weight that is not an integer"]]
  (let [err (raises (fn [] (check:one-of two :weights ws)))]
    (assert (= :argument-error (err :error)) why)
    (assert (string/starts-with? (err :message) "one-of: expected :weights")
            (string why ", in a message that names :weights"))))

(println "check-weights: all tests passed")
