(elle/epoch 22)
; audited: 2026-12-23
; std/check: the integers a random case draws near an earlier one of the case, the small ones, and what neither may touch.
; docs/stdlib/check/integers.md
;
; The counter-factual: a chooser that kept its earlier choices from one case
; to the next, that favored in every case, or that reused across two bounds
; still makes close pairs, so a test that asked only for those would pass.
; A step of 1 between choices is a change of sign in a range across 0, so a
; chooser that stepped no further would make no signed pair one apart.
;
; Two uniform draws below 2^40 are close less than once in 10^11 pairs, so a
; close pair of large integers here is a reused choice.

(def check ((import "std/check")))
(include-file "check/parts.lisp")
(include-file "check/helpers.lisp")

(def big (bit/shl 1 40))
(def from-0 (check:int 0 big))
(def signed (check:int (- big) big))

(defn large? [n]
  "Whether N is no edge, and too large for a small choice to come near by
   chance."
  (< 1000000 (abs n) (- big 2)))

(defn near? [a b]
  "Whether A and B are both large and at most 2 apart."
  (and (large? a) (large? b) (<= (abs (- a b)) 2)))

(defn any-near? [xs]
  "Whether two of the integers XS are near, which sorting puts side by side."
  (let [s (sort xs)]
    (any? (fn [i] (near? (get s i) (get s (+ i 1)))) (range (- (length s) 1)))))

(defn small? [n]
  "Whether N is no edge, and below 1000."
  (< 1 n 1000))

(defn count-if [pred xs]
  "How many of XS PRED holds for."
  (length (filter pred xs)))

(defn pairs-of [g]
  "A sample of 1000 pairs of G, but for those that hold an edge or a small
   integer."
  (filter (fn [[a b]] (and (large? a) (large? b)))
          (check:sample (check:tuple g g) :count 1000)))

; ── an earlier choice, and the choices near it ────────────────────────
(let [ps (pairs-of from-0)]
  (each d in [-2 -1 1 2]
    (assert (< 3 (count-if (fn [[a b]] (= d (- b a))) ps))
            (string "some second integers are the first plus " d)))
  (assert (< 20 (count-if (fn [[a b]] (= a b)) ps) 200)
          "and about one pair in 20 is large and equal"))

(let [ps (pairs-of signed)]
  (assert (< 20 (count-if (fn [[a b]] (= a b)) ps) 200)
          "a range across 0 reuses as often")
  (each [what near] in [["one more" (fn [[a b]] (= 1 (- b a)))]
                        ["one less" (fn [[a b]] (= 1 (- a b)))]
                        ["the opposite" (fn [[a b]] (= 0 (+ a b)))]]
    (assert (< 3 (count-if near ps))
            (string "and there some second integers are " what))))

(assert (any? (fn [[a _ b]] (near? a b))
              (check:sample (check:tuple from-0 (check:bool) from-0) :count 200))
        "a draw between two integers does not hide the first")

; ── what a case does not reuse ────────────────────────────────────────
(let [rows (check:sample (apply check:tuple
                                (map (fn [_] from-0) (->array (range 20))))
                         :count 400)
      apart (count-if (fn [xs] (not (or (any-near? xs) (any? small? xs)))) rows)]
  (assert (< 140 apart 260)
          (string "about half the cases hold no near and no small integer: "
                  apart " of 400")))

(assert (not (any-near? (check:sample from-0 :count 1000)))
        "a case reuses no choice of the case before it")

(let [other (check:int 0 (+ big 1))]
  (assert (not (any? (fn [[a b]] (near? a b))
                     (check:sample (check:tuple from-0 other) :count 1000)))
          "nor a choice of a draw of another bound"))

(let [seen @[]]
  (check:run (check:tuple from-0 from-0)
             (fn [[a _]]
               (push seen a)
               false) :depth 0 :shrinks 0 :explain 400)
  (assert (< 300 (length seen)) "the run varied its case")
  (assert (not (any-near? (freeze seen)))
          "nor does a variation of :explain reuse one of another variation"))

(each seed in (range 3)
  (assert (get (check:run (check:unique (check:int 0 1000000) 25 :min 25)
                          (fn [_] true) :depth 0 :seed seed) :passed)
          (string "seed " seed ": 25 distinct integers do not skip too often")))

; ── small integers ────────────────────────────────────────────────────
(let [n (count-if small? (check:sample from-0 :count 1000))]
  (assert (< 10 n 100)
          (string "a few in a hundred integers are small: " n " of 1000")))
(let [xs (check:sample signed :count 1000)]
  (assert (< 3 (count-if small? xs))
          "a range across 0 has small integers above 0")
  (assert (< 3 (count-if (fn [n] (small? (- n))) xs)) "and below it"))
(assert (< 650 (count-if large? (check:sample from-0 :count 1000)))
        "most integers come from the whole range")

; ── every random case stays in range, and replays ─────────────────────
(def widest (- (bit/shl 1 62) 1))
(each [lo hi] in [[5 5] [0 1] [-1 1] [-3 8] [7 9] [0 widest]
                  [(- (bit/shl 1 61)) (- (bit/shl 1 61) 1)]]
  (let [n (check:int lo hi)
        g (check:array-of n 12 :min 2)
        next-source (random:sources 5 100)]
    (repeat 100
      (let [src (next-source)
            v (g (src :draw))
            choices (((src :record)) :choices)]
        (assert (all? (fn [x] (<= lo x hi)) v)
                (string "each integer is from " lo " to " hi))
        (assert (= v (g ((source:replay choices) :draw)))
                "and a replay of the case's choices makes them")))))

(let [one (check:tuple (check:int 5 5) (fn [draw] (draw 1000)))
      none (check:tuple (check:constant 5) (fn [draw] (draw 1000)))]
  (assert (= (check:sample one :seed 3 :count 20)
             (check:sample none :seed 3 :count 20))
          "an integer of one value reads nothing from the stream"))

; ── a number draw of a generator's own ────────────────────────────────
(defn own [edges]
  "A generator of two number draws below 2^40 that name EDGES."
  (fn [draw] [(draw big edges :number) (draw big edges :number)]))
(each edges in [nil [] [7]]
  (assert (< 10
             (count-if (fn [[a b]] (near? a b))
                       (check:sample (own edges) :count 400)))
          (string "a number draw reuses with the edges " edges)))
(assert (= [[0 0] [0 1] [1 0]] (check:enumerate (own [7]) 1))
        "the enumeration ignores what a number draw favors")
(assert (= [3 9] ((own [7]) ((source:replay [3 9]) :draw)))
        "and so does a replay")

(def any-draw ((source:replay []) :draw))
(each [f why] in [[(fn [] (any-draw 10 [10] :number))
                   "a number draw refuses an edge past its bound"]
                  [(fn [] (any-draw 0 [] :number)) "and a bound of 0"]
                  [(fn [] (any-draw 10 [9] :digit)) "and a word but :number"]]
  (assert (= :argument-error (get (raises f) :error)) why))

; ── a property that fails on close integers ───────────────────────────
; github.com/jlink/shrinking-challenge calls this one "difference".
(let [positive (check:int 1 2147483647)
      pair (check:tuple positive positive)]
  (each [bad? smallest] in [[(fn [d] (= d 0)) [10 10]]
                            [(fn [d] (<= 1 d 4)) [10 6]]
                            [(fn [d] (= d 1)) [10 9]]]
    (each seed in (range 3)
      (let [r (check:run pair
                         (fn [[a b]] (or (< a 10) (not (bad? (abs (- a b))))))
                         :depth 0 :trials 400 :seed seed)]
        (assert (= smallest (get r :value))
                (string "seed " seed ": a run finds and shrinks to " smallest))))))

(println "check-integers: all tests passed")
