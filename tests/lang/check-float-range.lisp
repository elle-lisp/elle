(elle/epoch 22)
; audited: 2026-12-20
; std/check: the float each choice sequence of a ranged check:float makes, the ends a sample reaches, and the arguments it refuses.
; docs/stdlib/check/data.md
; docs/stdlib/check/arguments.md
;
; The counter-factual: `=` holds 0.0 and -0.0 equal, so a range from 0.0 that
; makes -0.0 passes a test of `<=`. Each test of a value compares bit
; patterns. An infinity that drew no fraction would be one draw simpler than
; 1.0, so the draws of each kind of float are counted.

(def check ((import "std/check")))
(include-file "check/parts.lisp")
(include-file "check/helpers.lisp")

(def top (- (bit/shl 1 52) 1))
(def half (bit/shl 1 51))
(def pos-inf (math/inf))
(def neg-inf (math/-inf))
(def nan (math/f64-from-bits 0x7ff8000000000000))

(defn bits-of [g choices]
  "The bit pattern of the float G makes from a replay of CHOICES."
  (math/f64-bits (g ((source:replay choices) :draw))))

(defn bounds-of [g choices]
  "The bound of each draw G makes from a replay of CHOICES."
  (let [src (source:replay choices)]
    (g (src :draw))
    (((src :record)) :bounds)))

(defn patterns [xs]
  (map math/f64-bits xs))

(def unit (check:float 0.0 1.0))
(def cut (check:float 3.0 100.0))
(def below (check:float -100.0 -3.0))
(def around (check:float -2.0 2.0))
(def every (check:float neg-inf pos-inf))
(def place-100 (bit/and top (math/f64-bits 100.0)))

; ── the float each choice sequence makes ──────────────────────────────
(each [g choices x what] in [[unit [] 0.0
                              "0.0, the simplest float of a range that holds it"]
                             [unit [0 1] 0.0 "a range from 0.0 holds no -0.0"]
                             [(check:float (math/f64-from-bits 1) 1.0) [] 1.0
                              "a range above 0.0 holds no zero"]
                             [(check:float -0.0 1.0) [0 1] -0.0
                              "a range from -0.0 holds both zeros"]
                             [unit [1] 1.0 "the one float of power 0"]
                             [unit [2 0 1] 0.75
                              "a power held whole draws its fraction as check:float"]
                             [unit [1024] (math/f64-from-bits half)
                              "the last choice is a subnormal"]
                             [cut [] 3.0
                              "the least fraction the range holds of its first power"]
                             [cut [5] 64.0 "the last power"]
                             [cut [5 0 place-100] 100.0 "whose last place is hi"]
                             [below [] -3.0 "a range below 0 draws the one sign"]
                             [below [5 0 place-100] -100.0
                              "and its last place is lo"]
                             [around [1 1] -1.0 "the sign follows the exponent"]
                             [around [2] 2.0 "hi alone, of its power"]
                             [around [2 1] -2.0 "and lo alone"]
                             [every [2048] pos-inf "choice 2048 is an infinity"]
                             [every [2048 1] neg-inf "of either sign"]
                             [every [2048 0 1] pos-inf "and never a NaN"]]
  (assert (= (math/f64-bits x) (bits-of g choices))
          (string choices " makes " what)))

(assert (= (patterns [0.0 1.0 0.5 0.75 0.25])
           (patterns (check:enumerate unit 3)))
        "a zero, the one float of power 0, then the powers below it")
(let [one (math/f64-bits 1.0)
      four (check:float 1.0 (math/f64-from-bits (+ one 3)))]
  (assert (= [one (+ one 1) (+ one 2) (+ one 3)]
             (patterns (check:enumerate four 9)))
          "each float of a range has one case"))

; ── the draws of each float ───────────────────────────────────────────
(assert (= [2 3 3 3]
           (map (fn [c] (length (bounds-of every c))) [[0] [1] [2047] [2048]]))
        "a zero draws twice, and each other float three times, an infinity too")
(assert (= [1025 1 1] (bounds-of unit [1])) "one sign and one fraction")
(assert (= [6 1 (+ place-100 1)] (bounds-of cut [5]))
        "a power the range cuts draws a place among its fractions")
(assert (= [1026 2 (bit/shl 1 52)] (bounds-of around [1]))
        "a power held whole for both signs draws the sign, then any fraction")

; ── what a sample holds ───────────────────────────────────────────────
(defn times [xs x]
  "How many of XS have the bit pattern of X."
  (count-of (patterns xs) (math/f64-bits x)))

(each [g lo hi what] in [[unit 0.0 1.0 "0.0 to 1.0"]
                         [cut 3.0 100.0 "3.0 to 100.0"]
                         [below -100.0 -3.0 "-100.0 to -3.0"]
                         [around -2.0 2.0 "-2.0 to 2.0"]]
  (let [all (check:sample g :seed 3 :count 2000)]
    (assert (all? (fn [x] (and (float? x) (<= lo x hi))) all)
            (string what ": each sampled float is in the range"))
    ; With no edge, a sample of this size holds an end of a cut power once
    ; in two million draws.
    (assert (> (times all lo) 5) (string what ": lo is an edge"))
    (assert (> (times all hi) 5) (string what ": hi is an edge"))))

(assert (all? (fn [x] (>= (math/f64-bits x) 0))
              (check:sample unit :seed 4 :count 2000))
        "no float of a range from 0.0 holds the sign bit")
(let [all (check:sample around :seed 5 :count 2000)]
  (assert (and (> (times all 0.0) 5) (> (times all -0.0) 5))
          "a range across 0 holds both zeros")
  (assert (and (any? (fn [x] (< x -1.0)) all) (any? (fn [x] (> x 1.0)) all))
          "and floats of both signs"))
(let [all (check:sample every :seed 6 :count 2000)]
  (assert (not (any? nan? all)) "a range of every number holds no NaN")
  (assert (and (hits? (patterns all) (math/f64-bits pos-inf))
               (hits? (patterns all) (math/f64-bits neg-inf)))
          "and holds both infinities"))
; With hi at 0.0 the zeros are an edge of the first draw. The subnormals
; share their exponent field, and an edge there would make 80 of them.
(let [all (check:sample (check:float neg-inf 0.0) :seed 7 :count 2000)]
  (assert (< (length (filter (fn [x]
                               (and (< -2.2250738585072014e-308 x)
                                    (not (= x 0.0)))) all)) 20)
          "an end at 0.0 makes the zeros an edge, and not the subnormals"))

; ── a float of a range shrinks ────────────────────────────────────────
(each seed in [0 1 2 3 4]
  (let [r (check:run around (fn [x] (not (< x 0.0))) :depth 0 :seed seed)]
    (assert (= [1 1 0] (r :choices))
            (string "seed " seed ": a negative float shrinks to -1.0")))
  (let [r (check:run unit (fn [x] (= x 0.0)) :depth 0 :seed seed)]
    (assert (= [1 0 0] (r :choices))
            (string "seed " seed ": a float above 0.0 shrinks to 1.0")))
  (let [r (check:run every (fn [x] (not (inf? x))) :depth 0 :seed seed
                     :trials 2000)]
    (assert (= [2048 0 0] (r :choices))
            (string "seed " seed ": an infinity shrinks to inf"))))

; ── arguments, no capability, and the submodule ───────────────────────
(each [f why] in [[(fn [] (check:float 1.0 0.0)) "float refuses a lo above hi"]
                  [(fn [] (check:float 0.0 -0.0)) "and 0.0 to -0.0"]
                  [(fn [] (check:float nan 1.0)) "and a lo that is a NaN"]
                  [(fn []
                     (check:float (math/f64-from-bits
                                    (bit/or (bit/shl 1 63) (math/f64-bits nan)))
                                  1.0)) "and a NaN with its sign bit"]
                  [(fn [] (check:float 0.0 nan)) "and a hi that is a NaN"]
                  [(fn [] (check:float 0 1)) "and integers"]
                  [(fn [] (check:float 0.0)) "and one end alone"]]
  (let [err (raises f)]
    (assert (= :argument-error (err :error)) why)
    (assert (string/starts-with? (err :message) "float: ")
            (string why ": the message names float"))))

(let [r (check:run cut (fn [_] true) :trials 20 :deny |:io :exec :ffi :ambient|)]
  (assert (r :passed) "a float of a range needs no capability"))

(assert (= (patterns (check:enumerate unit 3))
           (patterns (run:enumerate (float:float 0.0 1.0) 3)))
        "the float submodule makes what the module makes")

(println "check-float-range: all tests passed")
