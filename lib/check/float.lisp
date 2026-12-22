(elle/epoch 22)
; audited: 2026-12-21
;; The generator of floats: the fields of a double, drawn in an order where a smaller choice makes a simpler float, and the way back.
;; docs/stdlib/check/data.md
;; docs/stdlib/check/reflect.md
;; docs/stdlib/check/overview.md
;;
;; A double is a sign bit, 11 bits of exponent and 52 bits of fraction. An
;; exponent field of 0 holds the zeros and the subnormals, and one of 2047
;; the infinities and the NaNs. Any other field holds the power of two less
;; 1023. Each generator goes back from a float to the choices of its fields,
;; and reflect.lisp replays them, so a wrong way back answers nil.

(fn [&named errors gen reflect back]
  (def fractions (bit/shl 1 52))
  (def top (- fractions 1))
  (def half (bit/shl 1 51))
  (def magnitudes 0x7fffffffffffffff)

  ; The choices of the first draw: a zero, then each power of two, then the
  ; subnormals, then the infinities and the NaNs.
  (def subnormal 2047)
  (def special 2048)
  (def exponent-edges [0 1 2045 2046 subnormal special])

  (defn reversed [m]
    "The 52 bits of M in the opposite order."
    (var out 0)
    (var left m)
    (repeat 52
      (assign out (bit/or (bit/shl out 1) (bit/and left 1)))
      (assign left (bit/shr left 1)))
    out)

  (defn fraction [draw]
    "A fraction of any 52 bits. Choice 0 is no bit, and the edges are that
     choice, the least bit alone and every bit."
    (reversed (draw fractions [0 half top])))

  (defn fraction-above-0 [draw]
    "A fraction of 52 bits that are not all 0, as the choice one less than
     `fraction` has for it."
    (reversed (+ 1 (draw top [0 (- half 1) (- top 1)]))))

  (defn fields [x]
    "The sign bit, the exponent field and the fraction of the float X."
    (let [bits (math/f64-bits x)
          m (bit/and bits magnitudes)]
      [(if (< bits 0) 1 0) (bit/shr m 52) (bit/and m top)]))

  (defn choices-of [x]
    "The choices any-float draws for the float X."
    (let [[sign e f] (fields x)]
      (cond
        (= e 0)
          (if (= f 0)
            [0 sign]
            [subnormal (- (reversed f) 1) sign])
        (= e 2047)
          (if (= f 0)
            [special 0 sign]
            [special 1 (- (reversed f) 1) sign])
        true
          [(+ 1 (back:choice-of-int -1022 1023 (- e 1023))) (reversed f) sign])))

  (defn any-float []
    "A generator of a float of any 64-bit pattern. It draws the exponent, the
     fraction and then the sign, and a zero draws no fraction."
    (let [forward (fn [draw]
                    (let [x (draw (+ special 1) exponent-edges)
                          magnitude (cond
                                      (= x 0) 0
                                      (= x subnormal) (fraction-above-0 draw)
                                      (= x special)
                                        (bit/or (bit/shl 2047 52)
                                          (if (= 0 (draw 2))
                                            0
                                            (fraction-above-0 draw)))
                                      true
                                        (bit/or
                                          (bit/shl
                                            (+ 1023
                                              (gen:int-of-choice -1022 1023
                                                (- x 1))) 52) (fraction draw)))]
                      (math/f64-from-bits
                        (bit/or (bit/shl (draw 2) 63) magnitude))))]
      (reflect:reflective forward (fn [v] (when (float? v) (choices-of v))))))

  ; A range holds, for each sign, a run of magnitudes: the 63 bits under the
  ; sign bit. A class is one choice of the first draw above: an exponent
  ; field and the fractions it has, which the range can hold whole or cut.

  (defn key [x]
    "The integer that orders the float X, with -0.0 below 0.0."
    (let [bits (math/f64-bits x)
          m (bit/and bits magnitudes)]
      (if (< bits 0) (- -1 m) m)))

  (defn spans [lo hi]
    "The magnitudes the range from LO to HI holds for each sign, as an array
     the sign bit indexes: [least most], or nil for a sign it does not hold."
    (let [l (math/f64-bits lo)
          h (math/f64-bits hi)
          lm (bit/and l magnitudes)
          hm (bit/and h magnitudes)]
      [(when (>= h 0)
         [(if (>= l 0) lm 0) hm])
       (when (< l 0)
         [(if (< h 0) hm 0) lm])]))

  (defn held [span e least most]
    "The fractions from LEAST to MOST of exponent field E that SPAN holds, as
     [from to], or nil when it holds none."
    (when span
      (let [base (bit/shl e 52)
            from (max least (- (get span 0) base))
            to (min most (- (get span 1) base))]
        (when (<= from to) [from to]))))

  (defn class-of [x]
    "The exponent field, the least fraction and the most of choice X of the
     first draw. Choice 2048 is an infinity alone."
    (cond
      (= x 0) [0 0 0]
      (= x subnormal) [0 1 top]
      (= x special) [2047 0 0]
      true
        [(+ 1023 (gen:int-of-choice -1022 1023 (- x 1))) 0 top]))

  (defn classes-of [lo hi]
    "Each class the range from LO to HI holds a float of, in the order of the
     first draw: its exponent field, the fractions it has, the fractions the
     range holds for each sign, and the signs it holds."
    (let [[positive negative] (spans lo hi)
          out @[]]
      (each x in (range (+ special 1))
        (let [[e least most] (class-of x)
              p (held positive e least most)
              n (held negative e least most)]
          (when (or p n)
            (push out
                  {:exponent e
                   :whole [least most]
                   :held [p n]
                   :signs (cond
                            (and p n) [0 1]
                            p [0]
                            true [1])}))))
      (freeze out)))

  (defn index-of [classes x]
    "The index of the class of CLASSES that holds the float X."
    (let [[_ e f] (fields x)]
      (var at 0)
      (each i in (range (length classes))
        (let [c (get classes i)
              [least most] (c :whole)]
          (when (and (= e (c :exponent)) (<= least f) (<= f most)) (assign at i))))
      at))

  (defn place-of [classes x]
    "The choices float-in draws among CLASSES for the float X, or nil when
     no class holds X with its sign."
    (let [[sign e f] (fields x)
          holds? (fn [c]
                   (let [span (get (c :held) sign)]
                     (and span (= e (c :exponent)) (<= (get span 0) f)
                          (<= f (get span 1)))))
          i (find-index holds? classes)]
      (when i
        (let [c (get classes i)
              [from to] (get (c :held) sign)
              [least most] (c :whole)]
          [i (find-index (fn [s] (= s sign)) (c :signs))
           ...(cond
                (= most 0) (if (= 0 e) [] [0])
                (and (= from least) (= to most))
                  [(if (= least 0) (reversed f) (- (reversed f) 1))]
                true [(- f from)])]))))

  (defn float-in [lo hi]
    "A generator of a float from LO to HI. It draws the class, the sign and
     then the fraction. A zero draws no fraction, and an infinity draws its
     one."
    (let [classes (classes-of lo hi)
          edges (sort (->array (set 0 (- (length classes) 1)
                                    (index-of classes lo) (index-of classes hi))))
          forward (fn [draw]
                    (let [c (get classes (draw (length classes) edges))
                          sign (get (c :signs) (draw (length (c :signs))))
                          [from to] (get (c :held) sign)
                          [least most] (c :whole)
                          f (cond
                              (= most 0)
                                (if (= 0 (c :exponent)) 0 (draw 1))
                              (and (= from least) (= to most))
                                (if (= least 0)
                                  (fraction draw)
                                  (fraction-above-0 draw))
                              true
                                (+ from (draw (+ 1 (- to from)) [0 (- to from)])))]
                      (math/f64-from-bits
                        (bit/or (bit/shl sign 63)
                                (bit/or (bit/shl (c :exponent) 52) f)))))]
      (reflect:reflective forward
                          (fn [v] (when (float? v) (place-of classes v))))))

  (defn float-of [&opt lo hi]
    "A generator of a float: of any 64-bit pattern with no argument, or from
     LO to HI, where -0.0 is below 0.0 and no float is a NaN."
    (if (and (nil? lo) (nil? hi))
      (any-float)
      (begin
        (errors:expect (and (float? lo) (float? hi) (not (nan? lo))
                            (not (nan? hi)) (<= (key lo) (key hi))) "float"
                       "no argument, or two floats lo <= hi that are not NaN"
                       (string lo " and " hi))
        (float-in lo hi))))

  {:float float-of})
