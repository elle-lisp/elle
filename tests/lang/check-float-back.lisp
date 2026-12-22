(elle/epoch 22)
; audited: 2026-12-21
; std/check: the choices check:float answers for a float, in both its forms, and the values it answers none for.
; docs/stdlib/check/reflect.md
; docs/stdlib/check/data.md
;
; The counter-factual: a way back that went by the value of a float, and not
; by its bits, answers one case for both zeros and none for a NaN. So the
; tests here name both zeros, a NaN of each sign and a subnormal, and compare
; each replayed float with identical?.

(def check ((import "std/check")))

(def of-bits math/f64-from-bits)
(def half (bit/shl 1 51))
(def top (- (bit/shl 1 52) 1))
(def infinity (/ 1.0 0.0))
(def quiet-nan 0x7ff8000000000000)

(defn replayed [g cs]
  "The value of the case of G whose draws answer the choices CS."
  (get (check:run g (fn [_] false) :choices cs :shrinks 0) :original))

(defn reflects [g x cs why]
  "Assert that G answers the choices CS for the float X, and that CS replays
   to X."
  (assert (= cs (check:reflect g x)) why)
  (assert (identical? x (replayed g cs))
          (string why ", and the choices replay to it")))

(defn makes-none [g vs why]
  "Assert that G answers nil for each value of VS."
  (each v in vs
    (assert (nil? (check:reflect g v)) (string why ": " v))))

(defn round-trips [g why]
  "Assert that each float G makes reflects to choices that replay to it."
  (assert (check:assert g
                        (fn [x]
                          (let [cs (check:reflect g x)]
                            (and cs (identical? x (replayed g cs)))))
                        :trials 500) why))

; ── a float of any bit pattern ────────────────────────────────────────
(def floats (check:float))
(reflects floats 0.0 [0 0] "a zero is its sign")
(reflects floats -0.0 [0 1] "and -0.0 is a case of its own")
(reflects floats 1.0 [1 0 0] "the power 0, no fraction bit, positive")
(reflects floats -1.5 [1 1 1] "the first fraction bit, negative")
(reflects floats 2.0 [2 0 0] "the power 1")
(reflects floats 0.5 [3 0 0] "the power -1")
(reflects floats (of-bits 0x7fefffffffffffff) [2046 top 0]
          "the greatest float: the last power and every fraction bit")
(reflects floats (of-bits 1) [2047 (- half 1) 0]
          "the least subnormal: the last bit is the first of its choice")
(reflects floats infinity [2048 0 0] "an infinity")
(reflects floats (- infinity) [2048 0 1] "and the negative one")
(reflects floats (of-bits quiet-nan) [2048 1 0 0]
          "the NaN with the simplest fraction")
(reflects floats (of-bits (bit/or (bit/shl 1 63) (+ quiet-nan 1)))
          [2048 1 half 1] "a NaN of the other sign, with one more bit")
(makes-none floats [1 nil "1.0" [1.0] :a] "check:float makes a float alone")
(round-trips floats "each float of any bit pattern reflects")

; ── a float of a range ────────────────────────────────────────────────
(def unit (check:float 0.0 1.0))
(reflects unit 0.0 [0 0] "a zero of a range draws no fraction")
(reflects unit 1.0 [1 0 0] "the one float the range holds of power 0")
(reflects unit 0.5 [2 0 0] "the powers below it follow")
(reflects unit 0.75 [2 0 1] "with their fractions")
(makes-none unit [-0.0 1.5 -1.0 2.0 (of-bits quiet-nan) 1 nil]
            "a range makes a float it holds alone")

(def cut (check:float 3.0 100.0))
(reflects cut 3.0 [0 0 0] "the least float of a cut power is its first place")
(reflects cut (of-bits (+ 1 (math/f64-bits 3.0))) [0 0 1] "the next is the next")
(reflects cut 4.0 [1 0 0] "a whole power draws its fraction")
(reflects cut 100.0 [5 0 (* 9 (bit/shl 1 48))]
          "the greatest float is the last place of the last power")
(makes-none cut [2.5 100.5 0.0] "and no float past either end")

(def signed (check:float -2.0 2.0))
(reflects signed -1.0 [1 1 0] "the sign is drawn before the fraction")
(reflects signed -0.0 [0 1] "a range across 0 holds both zeros")
(reflects signed -2.0 [2 1 0] "one end")
(reflects signed (of-bits 1) [1025 0 (- half 1)]
          "a class of subnormals the range holds whole draws as check:float")
(makes-none signed [2.5 -2.5] "and nothing past it")

(def wide (check:float (- infinity) infinity))
(reflects wide infinity [2048 0 0] "an infinity of a range draws three times")
(reflects wide (- infinity) [2048 1 0] "of either sign")
(makes-none wide [(of-bits quiet-nan)] "and no range makes a NaN")

(round-trips unit "each float from 0.0 to 1.0 reflects")
(round-trips cut "each float of a range that cuts its end powers")
(round-trips signed "each float of a range across 0")
(round-trips wide "each float that is no NaN")
(round-trips (check:float 1.5 1.5) "the one float of a range of one")
(round-trips (check:float (of-bits 1) (of-bits 5)) "each of five subnormals")

; ── an example of a run ───────────────────────────────────────────────
(let [r (check:run floats (fn [x] (not (nan? x)))
                   :examples [(of-bits (+ quiet-nan 5))] :depth 0 :trials 0)]
  (assert (= [:example [2048 1 0 0]] [(r :origin) (r :choices)])
          "a NaN is an example of a run, and shrinks to the simplest NaN"))

(println "check-float-back: all tests passed")
