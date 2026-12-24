(elle/epoch 22)
; audited: 2026-12-25
; std/check: how a run counts, bounds, skips and reports the cases that hold pairs of edges.
; docs/stdlib/check/pairs.md
;
; The counter-factual: a phase that counts a pair as held when the generator
; skipped its case would leave out each pair that skips beside one edge and
; passes beside another.

(def check ((import "std/check")))

(include-file "check/helpers.lisp")
(include-file "check/pairs.lisp")

(def pair (check:tuple n n))

; ── cases that skip ───────────────────────────────────────────────────
(let [rising (check:filter (fn [[a b]] (< a b)) pair)
      seen (called-with rising :trials 20)]
  (assert (= [[-1000 0] [-1000 1000] [0 1000]]
             (sort (slice seen 0 (- (length seen) 20))))
          "a filter leaves each pair that it keeps"))

(let [low (check:filter (fn [xs] (< (fold + 0 xs) 1001)) (check:tuple n n n))
      seen (called-with low)
      rows (slice seen 1 (- (length seen) 100))]
  (assert (= [] (unmet rows 0 ends 1 [-1000 0]))
          "a pair that skips beside one edge is tried beside another"))

(let [edge? (fn [x] (hits? ends x))
      r (check:run pair
                   (fn [[a b]]
                     (check:assume (not (and (edge? a) (edge? b))))
                     true) :depth 0 :trials 10 :skips 5)]
  (assert (= true (r :passed))
          "the pairs a property skips do not count to :skips")
  (assert (>= (r :skipped) 10) "but they count as skipped"))

; ── the bound, and what the run counts ────────────────────────────────
(let [seen (called-with pair :trials 5)]
  (assert (< 6 (length seen) 12) "a run tests at most :trials cases of pairs"))
(assert (= 110 (get (check:run pair (fn [_] true) :depth 0) :cases))
        ":cases counts them")
(assert (= 1 (length (called-with pair :trials 0)))
        "a run with no trials tests no pair")

(let [@calls 0
      eight (fn [draw] (draw 8))
      g (check:map (fn [v]
                     (assign calls (+ calls 1))
                     v)
                   (apply check:tuple (map (fn [_] eight) (->array (range 16)))))]
  (called-with g :trials 10)
  (assert (< 11 calls 32)
          (string "the phase runs the generator at most :trials times to find "
                  "cases, and as often to test them: " calls)))

(let [r (check:run pair
                   (fn [_]
                     (check:classify true :any)
                     (check:cover 100 true :all)
                     true) :depth 0)]
  (assert (= {:all 100 :any 100} (r :classes)) "a case of a pair is in no class"))

(assert (= 7 (length (check:sample pair :count 7))) "check:sample tests no pair")

; ── the message of check:assert ───────────────────────────────────────
(let [err (raises (fn []
                    (check:assert pair (fn [p] (not (= p [1000 -1000])))
                                  :seed 4242)))]
  (assert (= :pairs (err :origin)) "the error names the phase")
  (assert (string/contains? (err :message)
                            "from the pairs of edges at seed 4242")
          "and so does its message, with the seed"))

(println "check-pairs-run: all tests passed")
