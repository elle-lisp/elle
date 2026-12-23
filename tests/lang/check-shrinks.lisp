(elle/epoch 22)
; audited: 2026-12-12
; std/check: the candidate cap, and shrinking by deletion, reordering, lowering choices together and moving between them.
; docs/stdlib/check/shrink.md
;
; The counter-factual: a shrinker that deletes and lowers alone keeps the
; order it found a case in, so [5 0 0] stays [5 0 0]. A cap that counts
; something other than candidates still stops a long shrink, so the cap tests
; count the property's calls.

(def check ((import "std/check")))

(include-file "check/helpers.lisp")

(def g (check:int 0 1000))
(defn below-17 [n]
  (< n 17))

; ── the cap on candidates ─────────────────────────────────────────────
(let [r (check:run g below-17 :choices [1000] :shrinks 0)]
  (assert (= [1000 false] [(r :value) (r :minimal)])
          "a cap of 0 keeps the case it was given"))

(assert (= true (get (check:run g below-17) :minimal))
        "a shrinker that finishes under the cap is minimal")

(var calls 0)
(defn counted [prop]
  "PROP, counting each call in CALLS."
  (fn [x]
    (assign calls (+ calls 1))
    (prop x)))

; Each of the five bools is a draw of bound 2. Deleting one is a shorter
; candidate, and its replay answers 0 past the end, so none is kept. The
; length is a draw of bound 1, which the shrinker never deletes: a shrinker
; that did would run a sixth candidate. The first case is all false, so no
; other step has a candidate.
(def five (check:array-of (check:bool) 5 :min 5))
(let [r (check:run five (counted (fn [_] false)) :shrinks 5)]
  (assert (= [true 7] [(r :minimal) calls])
          "a cap of 5 lets the first case, five candidates and a replay run"))
(assign calls 0)
(let [r (check:run five (counted (fn [_] false)) :shrinks 4)]
  (assert (= [false 6] [(r :minimal) calls])
          "and a cap of 4 stops the shrinker after four, then replays"))

; A run of k of the 45 elements starts at any of 46 - k places: 1035 runs.
; Each deletion leaves fewer than 45 elements, which passes, so the shrinker
; has more candidates than the default cap.
(assign calls 0)
(let [r (check:run (check:array-of (check:bool) 45)
                   (counted (fn [xs] (< (length xs) 45))) :choices [45])]
  (assert (= 45 (length (r :original))) "the choices make 45 elements")
  (assert (= false (r :minimal)) "the default cap stops the shrinker")
  (assert (= 1002 calls)
          "after the replayed case, 1000 candidates and the shrunk case again"))

(each [cap why] in [[-1 ":shrinks refuses a negative cap"]
                    [2.5 "and a cap that is not an integer"]]
  (let [err (raises (fn [] (check:run g below-17 :shrinks cap)))]
    (assert (= :argument-error (err :error)) why)
    (assert (string/contains? (err :message) "0 or more")
            (string why ", in a message that names the caps it takes"))))

(let [err (raises (fn [] (check:run g below-17 :sede 3)))]
  (assert (= :argument-error (err :error)) "run refuses an option it lacks")
  (assert (string/contains? (err :message) "sede") "and names it"))

; ── a choice that decides a later draw's bound ────────────────────────
; The counter-factual: a case kept as bits reads y out of line once k drops
; to 0, because x then reads 4 bits in place of 8. That candidate passes, and
; the shrinker stops at [1 0 100].
(def width-picked
  (check:bind (check:element [0 1])
              (fn [k]
                (check:tuple (check:constant k)
                             (check:int 0 (if (= k 0) 15 255)) (check:int 0 255)))))
(let [r (check:run width-picked (fn [[k x y]] (< y 100)) :choices [1 0 150])]
  (assert (= [0 0 100] (r :value))
          "lowering a choice keeps every later draw's choice"))

; ── the swap of two neighboring elements ──────────────────────────────
(def digits (check:array-of (check:int 0 9) 6 :min 3))
(defn small? [xs]
  (all? (fn [x] (< x 5)) xs))

(let [r (check:run digits small? :choices [0 5 0 0])]
  (assert (= [5 0 0] (r :original)) "the choices make [5 0 0]")
  (assert (= [0 0 5] (r :value)) "and two swaps move the 5 behind the zeros"))

(each seed in (range 5)
  (assert (= [0 0 5] (get (check:run digits small? :depth 0 :seed seed) :value))
          (string "seed " seed ": the zeros go first")))

; An inner array of two bools takes three choices and an empty one one.
; Neither deletion nor lowering reaches the other order, because each passes.
(let [nested (check:array-of (check:array-of (check:bool) 3) 3 :min 2)
      r (check:run nested (fn [xss] (all? (fn [xs] (< (length xs) 2)) xss))
                   :choices [0 2 0 0 0])]
  (assert (= [[false false] []] (r :original))
          "the choices make a long then a short")
  (assert (= [[] [false false]] (r :value))
          "a swap moves elements of different lengths"))

; A tuple's parts are no array's elements, so only a swap of two calls inside
; the same calls moves the full part behind the empty ones.
(let [part (check:array-of (check:int 0 9) 1)
      r (check:run (check:tuple part part part)
                   (fn [xss] (< (fold + 0 (fold concat [] xss)) 5))
                   :choices [1 5 0 0])]
  (assert (= [[] [] [5]] (r :value)) "two parts of one generator swap"))
(let [r (check:run (check:tuple (check:int 0 9) (check:int 0 9))
                   (fn [p] (not (= [0 5] (sort p)))) :choices [5 0])]
  (assert (= [0 5] (r :value)) "and so do two parts of two generators"))

; ── choices lowered together ──────────────────────────────────────────
; The counter-factual: lowering one choice alone ends the relation each
; property here needs, so a shrinker without these steps keeps each start.
(def three (check:tuple g g g))

; Lowering two of the three ends their equality with the third.
(let [r (check:run three (fn [[a b c]] (not (and (= a b c) (> a 0))))
                   :choices [700 700 700])]
  (assert (= [1 1 1] (r :value)) "every draw that holds one choice lowers"))

; The middle draw must stay 5, so the pair is the first draw and the last.
(let [r (check:run three
                   (fn [[a x c]] (not (and (>= a 10) (= x 5) (= 3 (- a c)))))
                   :choices [700 5 697])]
  (assert (= [10 5 7] (r :value))
          "a draw and a later one lower by the largest amount that fails"))

; The sum must stay at -1500 or less, so the first value rises toward 0 only
; while the second falls. An odd amount would flip both signs.
(let [signed (check:int -1000 1000)
      r (check:run (check:tuple signed signed) (fn [[a b]] (> (+ a b) -1500))
                   :choices [1600 1400])]
  (assert (= [-500 -1000] (r :value))
          "an even amount moves from one choice to a later one"))

; ── assert caps as run does ───────────────────────────────────────────
(let [err (raises (fn [] (check:assert g below-17 :choices [1000] :shrinks 0)))]
  (assert (= [1000] (err :choices)) "assert passes :shrinks to run"))

(let [err (raises (fn [] (check:assert g below-17 :seed 4242)))]
  (assert (string/contains? (err :message) "4242")
          "a seeded failure names its seed")
  (assert (= [17] (err :choices)) "and holds its choices"))

; A single swap passes, even though sorting the whole run still fails.
(let [digits (check:array-of (check:int 0 3) 3 :min 3)
      prop (fn [xs] (not (or (= xs [3 1 2]) (= xs [1 2 3]))))
      r (check:run digits prop :choices [0 3 1 2])]
  (assert (= [0 1 2 3] (r :choices)) "sort the whole run in one edit"))

; Zeroing only one or two draws passes. So does zeroing the final draw.
(let [digit (check:int 0 9)
      digits (check:tuple digit digit digit digit)
      prop (fn [xs] (not (or (= xs [5 6 7 4]) (= xs [0 0 0 4]))))
      r (check:run digits prop :choices [5 6 7 4])]
  (assert (= [0 0 0 4] (r :choices)) "zero the block and keep the next choice"))

; The inner length counts from its minimum, not from zero.
(let [inner (check:array-of (check:bool) 4 :min 2)
      g (check:tuple (check:array-of inner 2) (check:int 0 7))
      prop (fn [[xss suffix]]
             (or (< (fold + 0 (map length xss)) 4) (< suffix 7)))
      r (check:run g prop :choices [2 0 0 1 0 1 0 7])]
  (assert (= [1 2 0 0 0 0 7] (r :choices))
          "join arrays above a positive minimum"))

(println "check-shrinks: all tests passed")
