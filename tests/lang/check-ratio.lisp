(elle/epoch 22)
; audited: 2026-12-23
; std/check: the shrinker lowers two values that keep a ratio, in each range check:int names a number in.
; docs/stdlib/check/shrink.md
;
; The counter-factual: a shrinker that lowers two choices by one amount ends
; every ratio but 1:1, so each start here but the last stays where it is. One
; that reads a choice as the value itself passes in a range from 0 alone.
;
; The trap: across 0 the choices of -2000 and -1000 are 4000 and 2000, whose
; ratio is right too. An odd scale of it flips a sign, so a search over that
; reading alone can miss the smallest pair. The tests of negative values
; therefore ask for the signs.

(def check ((import "std/check")))

(defn from-example [g fails? v]
  "The value the case of V shrinks to, for a property that FAILS? breaks."
  (get (check:run g (fn [x] (not (fails? x))) :examples [v] :depth 0) :value))

(defn pair [lo hi]
  "A generator of two integers from LO to HI."
  (check:tuple (check:int lo hi) (check:int lo hi)))

(defn at-ratio? [p q]
  "A function that tells whether [A B] is at the ratio P:Q, and A is at least
   10 away from 0. A negative P or Q asks for a negative value."
  (fn [[a b]] (and (= (* q a) (* p b)) (>= (abs a) 10) (= (< a 0) (< p 0)))))

; ── each range, and each order ────────────────────────────────────────
(each [lo hi p q start smallest] in [[0 5000 2 1 [2000 1000] [10 5]]
                                     [0 5000 1 2 [1000 2000] [10 20]]
                                     [0 5000 3 2 [3000 2000] [12 8]]
                                     [1 5000 2 1 [2000 1000] [10 5]]
                                     [1 5000 1 3 [1000 3000] [10 30]]
                                     [-5000 5000 2 1 [2000 1000] [10 5]]
                                     [-5000 5000 -2 1 [-2000 1000] [-10 5]]
                                     [-5000 5000 2 -1 [2000 -1000] [10 -5]]
                                     [-5000 5000 -2 -1 [-2000 -1000] [-10 -5]]]
  (assert (= smallest (from-example (pair lo hi) (at-ratio? p q) start))
          (string start " at " p ":" q " in the range from " lo)))

; ── two draws with another between them ───────────────────────────────
(let [n (check:int 0 5000)]
  (assert (= [10 7 5]
             (from-example (check:tuple n n n)
                           (fn [[a x b]] (and (= x 7) ((at-ratio? 2 1) [a b])))
                           [2000 7 1000]))
          "the draw between two related ones keeps its choice"))

; ── the largest part of a ratio ───────────────────────────────────────
(assert (= [16 1] (from-example (pair 0 50000) (at-ratio? 16 1) [16000 1000]))
        "a ratio of 16:1 is taken")
(assert (= [17000 1000]
           (from-example (pair 0 50000) (at-ratio? 17 1) [17000 1000]))
        "and one of 17:1 is not")

(println "check-ratio: all tests passed")
