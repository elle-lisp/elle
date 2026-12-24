(elle/epoch 22)
; audited: 2026-12-25
; std/check: the cases a run tests between the enumeration and the random ones, which hold each pair of the edges of two draws.
; docs/stdlib/check/pairs.md
;
; The counter-factual: a phase that tests each edge of each draw alone holds
; every edge and misses most pairs, so the tests here ask for pairs. A phase
; that listed the draws of its first case alone would pass every test of a
; tuple, and never reach the elements of an array or the second branch of a
; one-of.

(def check ((import "std/check")))

(include-file "check/pairs.lisp")

(defn paired [g & opts]
  "The values of the cases that a run of G tests between its one enumerated
   case and its 100 random cases."
  (let [seen (called-with g ...opts)]
    (slice seen 1 (- (length seen) 100))))

; ── two draws ─────────────────────────────────────────────────────────
(let [rows (paired (check:tuple n n))]
  (assert (= [] (unmet rows 0 ends 1 ends))
          "each pair of two draws is in a case")
  (assert (= 9 (length rows)) "and each case holds a new one"))

(let [g (check:tuple (check:int -1000000 1000000) n)
      holds? (fn [[a b]] (not (and (= a -1000000) (= b 1000))))]
  (each seed in (range 5)
    (let [r (check:run g holds? :depth 0 :seed seed)]
      (assert (= [:pairs [-1000000 1000]] [(r :origin) (r :original)])
              (string "seed " seed ": the phase finds the one pair that fails"))
      (assert (= (r :original)
                 (get (check:run g holds? :choices (r :choices)) :original))
              "and its choices replay it"))))

(assert (= (paired (check:tuple n n) :seed 1) (paired (check:tuple n n) :seed 2))
        "every seed tests the same pairs")

; ── the draws that take part ──────────────────────────────────────────
(assert (= [] (paired n)) "a generator that draws once adds no case")
(assert (= [] (paired (check:constant 3)))
        "and neither does one that never draws")
(assert (= [] (paired (check:tuple n (check:int 5 5))))
        "a draw of one choice takes no part")

(let [rows (paired (apply check:tuple (map (fn [_] n) (->array (range 16)))))]
  (each j in (range 16)
    (each i in (range j)
      (assert (= [] (unmet rows i ends j ends))
              (string "the draws " i " and " j " hold each pair"))))
  (assert (<= (length rows) 40)
          (string "one case holds many pairs: " (length rows) " cases")))

(let [rows (paired (apply check:tuple (map (fn [_] n) (->array (range 20)))))]
  (assert (= [] (unmet rows 14 ends 15 ends)) "the first 16 draws take part")
  (assert (all? (fn [row] (all? zero? (slice row 16 20))) rows)
          "and each later one answers 0"))

(let [plain (fn [draw] (draw 1000))
      rows (paired (check:tuple plain n n))]
  (assert (all? (fn [row] (= 0 (get row 0))) rows)
          "a wide draw that names no edges answers 0")
  (assert (= [] (unmet rows 1 ends 2 ends)) "and hides no later draw"))

(let [rows (paired (check:tuple (fn [draw] (draw 8)) (fn [draw] (draw 9)) n))]
  (assert (= [] (unmet rows 0 (->array (range 8)) 2 ends))
          "a draw of 8 choices takes part with each")
  (assert (all? (fn [row] (= 0 (get row 1))) rows) "and one of 9 with none"))

(let [rows (paired (check:tuple (fn [draw] (draw 1000 [999]))
                                (fn [draw] (draw [1 9 90]))))]
  (assert (= [] (unmet rows 0 [0 999] 1 [0 1 2]))
          "a draw adds 0 to the edges it names, and weights are choices"))

(let [seen @[]]
  (check:run (check:tuple n n (check:function n))
             (fn [[_ _ f]]
               (push seen (f))
               true) :depth 0)
  (assert (all? zero? (slice (freeze seen) 1 (- (length seen) 100)))
          "a draw the property makes answers 0"))

; ── lengths ───────────────────────────────────────────────────────────
(defn lengths-of [most & opts]
  "Each length that the phase gives an array of at most MOST integers."
  (sort (distinct (map length (paired (check:array-of n most ...opts))))))

(assert (= [1 2] (lengths-of 50))
        "an array has up to 2 elements, and an empty one holds no pair")
(assert (= [1] (lengths-of 1)) "or as many as it can")
(assert (= [3 4 5] (lengths-of 50 :min 3)) "and up to 2 past its fewest")

(let [twos (filter (fn [xs] (= 2 (length xs))) (paired (check:array-of n 50)))]
  (assert (= [] (unmet twos 0 ends 1 ends))
          "two elements hold each pair, though a shorter array lacks one"))

; ── a branch, and a draw that decides later draws ─────────────────────
(let [far (check:tuple n n)
      rows (filter array?
                   (paired (check:one-of
                             [(check:constant :none) far (check:constant :last)])))]
  (assert (= [] (unmet rows 0 ends 1 ends))
          "a branch that choice 0 does not pick holds each of its pairs"))

(let [g (check:bind (check:bool)
                    (fn [long?] (if long? (check:tuple n n n) (check:tuple n))))
      rows (filter (fn [row] (= 3 (length row))) (paired g))]
  (each [i j] in [[0 1] [0 2] [1 2]]
    (assert (= [] (unmet rows i ends j ends))
            (string "the parts " i " and " j " of a bound tuple hold each pair"))))

(println "check-pairs: all tests passed")
