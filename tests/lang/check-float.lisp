(elle/epoch 22)
; audited: 2026-12-21
; std/check: the float each choice sequence of `check:float` makes, the floats a sample reaches, and how a float shrinks.
; docs/stdlib/check/data.md
;
; The counter-factual: `=` holds 0.0 and -0.0 equal and no NaN equal to
; itself, so a test that compares floats passes a generator that never makes
; -0.0 and cannot name the NaN it made. Each test here compares bit patterns.

(def check ((import "std/check")))
(include-file "check/parts.lisp")
(include-file "check/helpers.lisp")

(def floats (check:float))
(def sign (bit/shl 1 63))
(def top (- (bit/shl 1 52) 1))
(def half (bit/shl 1 51))

(defn bits-of [choices]
  "The bit pattern of the float a replay of CHOICES makes."
  (math/f64-bits (floats ((source:replay choices) :draw))))

(defn draws-of [choices]
  "How many draws a replay of CHOICES makes."
  (let [src (source:replay choices)]
    (floats (src :draw))
    (length (((src :record)) :choices))))

; ── the float each choice sequence makes ──────────────────────────────
(each [choices bits what] in [[[] 0 "0.0, the simplest float"]
                              [[0 1] sign "-0.0"]
                              [[1 0 0] (math/f64-bits 1.0) "1.0"]
                              [[1 0 1] (math/f64-bits -1.0) "-1.0"]
                              [[1 1 0] (math/f64-bits 1.5) "1.5"]
                              [[1 2 0] (math/f64-bits 1.25) "1.25"]
                              [[1 3 0] (math/f64-bits 1.75) "1.75"]
                              [[2 0 0] (math/f64-bits 2.0) "2.0"]
                              [[2 1 0] (math/f64-bits 3.0) "3.0"]
                              [[3 0 0] (math/f64-bits 0.5) "0.5"]
                              [[4 0 0] (math/f64-bits 4.0) "4.0"]
                              [[5 0 0] (math/f64-bits 0.25) "0.25"]
                              [[2045 0 0] 0x0010000000000000
                               "the least normal float"]
                              [[2046 0 0] 0x7fe0000000000000
                               "the largest power of two"]
                              [[2046 top 0] 0x7fefffffffffffff
                               "the largest float"]
                              [[2047 0 0] half
                               "the subnormal with the simplest fraction"]
                              [[2047 (- half 1) 0] 1 "the least subnormal"]
                              [[2047 (- top 1) 0] top "the largest subnormal"]
                              [[2047 0 1] (bit/or sign half)
                               "a negative subnormal"]
                              [[2048 0 0] (math/f64-bits (math/inf)) "inf"]
                              [[2048 0 1] (math/f64-bits (math/-inf)) "-inf"]
                              [[2048 1 0 0] 0x7ff8000000000000
                               "the NaN with the simplest fraction"]
                              [[2048 1 0 1] (bit/or sign 0x7ff8000000000000)
                               "that NaN with its sign bit"]
                              [[2048 1 (- half 1) 0] 0x7ff0000000000001
                               "the NaN with the least fraction"]
                              [[2048 1 (- top 1) 0] 0x7fffffffffffffff
                               "the NaN with every fraction bit"]]
  (assert (= bits (bits-of choices)) (string choices " makes " what)))

(assert (= [2 3 3 3 4]
           (map draws-of [[0 1] [1 0 0] [2047 0 0] [2048 0 0] [2048 1 0 0]]))
        "a zero draws twice, a NaN four times, and any other float three")

(assert (= (map math/f64-bits [0.0 -0.0 1.0 -1.0 1.5 2.0])
           (map math/f64-bits (check:enumerate floats 2)))
        "the enumeration starts at the zeros, then 1.0")

; ── each bit pattern has one case ─────────────────────────────────────
(let [seen @||
      next-source (random:sources 11 400)]
  (repeat 400
    (let [src (next-source)
          v (floats (src :draw))
          choices (((src :record)) :choices)]
      (assert (float? v) "a sampled value is a float")
      (assert (= (math/f64-bits v) (bits-of choices))
              "a replay of a random case's choices makes its bit pattern")
      (add seen (math/f64-bits v))))
  (assert (> (length seen) 300) "and random cases make many bit patterns"))

; ── the floats a sample reaches ───────────────────────────────────────
(let [all (check:sample floats :seed 3 :count 2000)
      patterns (apply set (map math/f64-bits all))]
  (assert (contains? patterns 0) "a sample reaches 0.0")
  (assert (contains? patterns sign) "and -0.0")
  (assert (any? inf? all) "and an infinity")
  (assert (any? nan? all) "and a NaN")
  (assert (any? (fn [b] (and (< 0 b) (<= b top))) (->array patterns))
          "and a subnormal")
  (assert (any? (fn [x] (> x 1e200)) all) "and a float above 1e200")
  (assert (any? (fn [x] (and (> x 0.0) (< x 1e-200))) all)
          "and a float between 0 and 1e-200")
  (assert (any? (fn [x] (< x 0.0)) all) "and a negative float")
  ; With no edge, about one float in two thousand has each of these fields.
  (let [fractions (map (fn [b] (bit/and top b)) (map math/f64-bits all))
        exponents (map (fn [b] (bit/and 0x7ff (bit/shr b 52)))
                       (map math/f64-bits all))]
    (each [f what] in [[0 "no fraction bit"] [top "every fraction bit"]
                       [1 "the least fraction bit alone"]]
      (assert (> (count-of fractions f) 30)
              (string "the edges of a fraction hold " what)))
    (each [e what] in [[1023 "0"] [1 "-1022"] [2046 "1023"]]
      (assert (> (count-of exponents e) 15)
              (string "the edges of the exponent hold the power " what)))))

; ── a float shrinks ───────────────────────────────────────────────────
(each seed in (range 5)
  (let [r (check:run floats (fn [x] (= x 0.0)) :depth 0 :seed seed)]
    (assert (= [1 0 0] (r :choices))
            (string "seed " seed ": a float that is not a zero shrinks to 1.0")))
  (let [r (check:run floats (fn [x] (not (< x 0.0))) :depth 0 :seed seed)]
    (assert (= [1 0 1] (r :choices))
            (string "seed " seed ": a negative float shrinks to -1.0")))
  (let [r (check:run floats (fn [x] (not (inf? x))) :depth 0 :seed seed
                     :trials 2000)]
    (assert (= [2048 0 0] (r :choices))
            (string "seed " seed ": an infinity shrinks to inf")))
  (let [r (check:run floats (fn [x] (not (nan? x))) :depth 0 :seed seed
                     :trials 2000)]
    (assert (= [2048 1 0 0] (r :choices))
            (string "seed " seed ": a NaN shrinks to the simplest NaN")))
  (let [r (check:run (check:array-of floats 6)
                     (fn [xs] (not (any? (fn [x] (< x 0.0)) xs))) :depth 0
                     :seed seed)]
    (assert (= [1 1 0 1] (r :choices))
            (string "seed " seed ": an array with a negative float shrinks to "
                    "[-1.0]"))))

(assert (= [0.0] (run:enumerate (float:float) 0))
        "the float submodule makes what the module makes")

(println "check-float: all tests passed")
