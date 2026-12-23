(elle/epoch 22)
; audited: 2026-12-21
; std/check: the nested values `recursive` makes at each depth, and how a nested value shrinks to a value inside it.
; docs/stdlib/check/data.md
;
; The counter-factual: a shrinker that only lowers choices turns a nested
; value into a leaf, and the draws that follow then take choices meant for
; other draws. Each shrinking test here names the one smallest failure, which
; that shrinker reaches for some seeds and not for others.
; A random case rarely fails on a leaf at depth 0 alone, and a leaf there
; moves up a level only when it starts with the draw each level starts with.
; So the replayed cases put the failing leaf at depth 0.

(def check ((import "std/check")))

(def digit (check:int 0 9))

(defn pair-of [t]
  (check:tuple t t))

(defn nested [t]
  (check:array-of t 3))

(assert (= (check:enumerate digit 3)
           (check:enumerate (check:recursive digit pair-of 0) 3))
        "recursive at depth 0 is its leaf")
(assert (= [0 1 2 [0 0] [0 1] [1 0]]
           (check:enumerate (check:recursive digit pair-of 1) 2))
        "recursive at depth 1: a leaf, or one level of leaves")
(assert (= [0 1 2 [0 0] [0 1] [0 [0 0]] [1 0] [[0 0] 0]]
           (check:enumerate (check:recursive digit pair-of 2) 2))
        "recursive at depth 2: each part is a leaf or one level more")

(defn levels [v]
  "How deep the arrays of V nest."
  (if (array? v)
    (+ 1 (fold max 0 (map levels v)))
    0))

(each v in (check:sample (check:recursive digit nested 3) :seed 6 :count 100)
  (assert (<= (levels v) 3) "a sampled value nests no deeper than depth"))
(assert (any? (fn [v] (= 3 (levels v)))
              (check:sample (check:recursive digit nested 3) :seed 6 :count 100))
        "and some sampled value nests that deep")

(defn small? [v]
  (if (array? v) (all? small? v) (< v 5)))

(each seed in (range 5)
  (let [r (check:run (check:recursive digit nested 4) small? :depth 0 :seed seed)]
    (assert (= 5 (r :value))
            (string "seed " seed ": a nested leaf shrinks to the leaf alone"))
    (assert (= [0 5] (r :choices)) "the choice of the leaf, then the leaf")))

(each seed in (range 5)
  (let [r (check:run (check:recursive digit nested 4) (fn [v] (< (levels v) 2))
                     :depth 0 :seed seed)]
    (assert (= [[]] (r :value))
            (string "seed " seed ": two levels shrink to the smallest two"))
    (assert (= [1 1 1 0] (r :choices)) "an array of one empty array")))

(let [r (check:run (check:recursive digit nested 0) small? :choices [0 7])]
  (assert (= [7 5 [0 5]] [(r :original) (r :value) (r :choices)])
          "at depth 0 a value draws its one choice, then the leaf"))

(each [choices original what] in [[[1 1 1 1 1 1 0 5] [[[5]]] "depth 1"]
                                  [[1 1 1 1 1 1 1 1 0 5] [[[[5]]]] "depth 0"]
                                  [[1 2 0 0 1 1 1 1 1 1 0 5] [0 [[[5]]]]
                                   "depth 0, beside a leaf"]]
  (let [r (check:run (check:recursive digit nested 4) small? :choices choices)]
    (assert (= original (r :original)) (string "the case holds a leaf at " what))
    (assert (= [5 [0 5]] [(r :value) (r :choices)])
            (string "a leaf at " what " shrinks to the leaf alone"))))

(defn big-pair? [v]
  "Whether V holds a pair of leaves whose first is 5 or more."
  (and (array? v)
       (or (and (int? (get v 0)) (int? (get v 1)) (>= (get v 0) 5))
           (any? big-pair? v))))

(each seed in (range 5)
  (let [r (check:run (check:recursive digit pair-of 4)
                     (fn [v] (not (big-pair? v))) :depth 0 :seed seed)]
    (assert (= [5 0] (r :value))
            (string "seed " seed ": a tree shrinks to the pair inside it"))
    (assert (= [1 0 5 0 0] (r :choices)) "a pair of two leaves")))

(println "check-recursive: all tests passed")
