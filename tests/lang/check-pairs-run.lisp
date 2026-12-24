(elle/epoch 22)
; audited: 2026-12-25
; std/check: how a run counts, bounds, skips and reports the cases that hold pairs of edges.
; docs/stdlib/check/pairs.md
;
; The counter-factual: a phase that counts a pair as held when the generator
; skipped its case would leave out each pair that skips beside one edge and
; passes beside another. A phase that dropped a pair after two skips would do
; the same once the simplest case skips too. A :pairs that only bounded the
; phase from above :trials would pass a test of 0 alone, so one test asks for
; the pairs without the random cases.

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

; The simplest case skips here, and so does a replay of it with two edges in
; place. An edge that the filter rejects makes a new pair each time, so a fill
; that looks for new pairs keeps to the rejected ones.
(let [top (check:filter (fn [[_ _ c]] (= c 1000)) (check:tuple n n n))]
  (each seed in (range 5)
    (let [rows @[]]
      (check:run top
                 (fn [v]
                   (push rows v)
                   true) :depth 0 :trials 1000 :skips 0 :seed seed)
      (assert (= [] (unmet (freeze rows) 0 ends 1 ends))
              (string "seed " seed
                      ": each pair beside the one edge a filter keeps")))))

(let [@calls 0
      g (check:map (fn [v]
                     (assign calls (+ calls 1))
                     v) pair)
      none (check:filter (fn [_] false) g)]
  (check:run none (fn [_] true) :depth 0 :trials 30 :skips 0)
  (assert (<= 30 calls 32)
          (string "pairs that no case holds stop at :trials runs: " calls)))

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

(let [both (called-with pair)
      off (called-with pair :pairs 0)]
  (assert (= 101 (length off)) ":pairs 0 turns the phase off")
  (assert (= (slice both 10 110) (slice off 1 101))
          "and the random cases stay as they are"))
(assert (= 10 (length (called-with pair :trials 0 :pairs 100)))
        ":pairs tests the pairs with no random case")
(assert (< 106 (length (called-with pair :pairs 8)) 110)
        ":pairs bounds the phase below :trials")
(assert (= (called-with pair) (called-with pair :pairs nil))
        "a nil :pairs is the default")

(let [low? (fn [[a b]] (< (+ a b) 900))
      origin (fn [& opts] (get (check:run pair low? :depth 0 ...opts) :origin))]
  (assert (= :pairs (origin)) "a pair of edges fails first")
  (assert (= :random (origin :pairs 0)) "and a random case without the phase"))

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
