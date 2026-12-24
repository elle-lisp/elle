(elle/epoch 22)
; audited: 2026-12-24
;; The SplitMix64 stream, the chooser it feeds, which decides on edges, weights, lengths and numbers, and the random sources built on it.
;; docs/stdlib/check/overview.md
;; docs/stdlib/check/lengths.md
;; docs/stdlib/check/integers.md

(fn [&named source]
  ; The constants are the unsigned 64-bit ones of SplitMix64, written as the
  ; signed integers with the same bits: 0x9E3779B97F4A7C15, 0xBF58476D1CE4E5B9
  ; and 0x94D049BB133111EB. Integers wrap at 64 bits, as the algorithm needs.
  (def gamma -7046029254386353131)
  (def mix-a -4658895280553007687)
  (def mix-b -7723592293110705685)

  (defn shift-right [x k]
    "X shifted right by K bits, with zeros in from the top. `bit/shr` copies
     the sign bit, so the result is masked to the 64 - K bits that remain."
    (bit/and (bit/shr x k) (- (bit/shl 1 (- 64 k)) 1)))

  (defn stream [seed]
    "A SplitMix64 stream from SEED, as a function of no arguments that answers
     its next bit. Each 64-bit output gives 64 bits, the most significant
     first."
    (var state seed)
    (var word 0)
    (var left 0)
    (fn []
      (when (= left 0)
        (assign state (+ state gamma))
        (let [a (* (bit/xor state (shift-right state 30)) mix-a)
              b (* (bit/xor a (shift-right a 27)) mix-b)]
          (assign word (bit/xor b (shift-right b 31))))
        (assign left 64))
      (assign left (- left 1))
      ; The lowest bit of the word shifted right by LEFT is bit LEFT of the
      ; word, whatever the sign bit copies in above it.
      (bit/and (bit/shr word left) 1)))

  (defn width [n]
    "How many bits write N less one: 0 for a bound of 1."
    (var k 0)
    (while (< (bit/shl 1 k) n) (assign k (+ k 1)))
    k)

  (defn read [next k]
    "K bits from NEXT as an integer, the most significant first."
    (var v 0)
    (repeat k
      (assign v (+ (* 2 v) (next))))
    v)

  (defn below [next n]
    "A choice from 0 to N less one, each as likely as any other: the bits of
     N less one's width, read again while they name N or more."
    (let [k (width n)]
      (var c (read next k))
      (while (>= c n) (assign c (read next k)))
      c))

  (defn part [r n t]
    "R * N / T rounded up, for R below T and N at most T. Once T passes
     2^31, R * N can pass 2^63 and wrap, so the quotient grows by one bit of
     N at a time, with a remainder that each step keeps below T."
    (if (<= t 0x80000000)
      (/ (+ (* r n) (- t 1)) t)
      (let [@q 0
            @left 0]
        (each k in (range (- (width (+ n 1)) 1) -1 -1)
          (assign q (* 2 q))
          (if (>= left (- t left))
            (begin
              (assign left (- left (- t left)))
              (assign q (+ q 1)))
            (assign left (* 2 left)))
          (when (= 1 (bit/and (bit/shr n k) 1))
            (if (>= left (- t r))
              (begin
                (assign left (- left (- t r)))
                (assign q (+ q 1)))
              (assign left (+ left r)))))
        (if (> left 0) (+ q 1) q))))

  (defn scaled [s n t]
    "S * N / T rounded up, for N from 1 to T, with no product past 64
     bits."
    (+ (* (/ s t) n) (part (mod s t) n t)))

  (defn pick [next xs]
    "An element of the array XS, each as often as the others."
    (get xs (below next (length xs))))

  (defn edge? [next edges]
    "Whether a draw answers one of EDGES: one time in 8, when it names any.
     It reads no bit when EDGES is nil or empty."
    (and edges (not (empty? edges)) (= 0 (read next 3))))

  (defn by-width [next n]
    "A choice from 0 to N less one that favors small ones: a width from 0 to
     N's, each as often as any other, then a choice below 2^width and N."
    (let [w (below next (+ (width n) 1))]
      (below next (min (bit/shl 1 w) n))))

  (defn length-choice [next n cap-of]
    "The choice of a length among N: the edge 0 or N less one one time in 8,
     else a choice by width that is at most the cap. CAP-OF answers the cap
     of N less one, or is nil for no cap."
    (let [s (- n 1)]
      (cond
        (= s 0) 0
        (= 0 (read next 3))
          (if (= 0 (below next 2)) 0 s)
        true
          (by-width next (+ 1 (if cap-of (cap-of s) s))))))

  (defn nearby [next n c]
    "C one time in 2, else the choice 1 or 2 to either side of it, or C when
     that choice is not from 0 to N less one."
    (if (= 0 (next))
      c
      (let [moved (+ c (pick next [-2 -1 1 2]))]
        (if (and (<= 0 moved) (< moved n)) moved c))))

  (defn numbers [next]
    "A function of the bound and the edges of a number draw that answers its
     choice. It keeps each choice it answers under its bound, so one function
     serves one case. The first draw that answers no edge decides whether the
     case favors small choices and earlier ones."
    (let [earlier @{}
          @favors nil]
      (defn favor? []
        (when (nil? favors)
          (assign favors (= 0 (next))))
        favors)
      (fn [n edges]
        (if (= n 1)
          0
          (let [kept (or (get earlier n) @[])
                c (cond
                    (edge? next edges) (pick next edges)
                    (not (favor?)) (below next n)
                    (and (not (empty? kept)) (= 0 (next)))
                      (nearby next n (pick next kept))
                    (= 0 (next)) (by-width next n)
                    true (below next n))]
            (push kept c)
            (put earlier n kept)
            c)))))

  (defn chooser [next &opt cap-of]
    "The chooser of one case, which reads its bits from NEXT. For the length
     of a repeated draw, it answers as `length-choice` does under CAP-OF, and
     for a number draw as `numbers` does. For a draw that names weights, it
     reads a choice below their sum and answers the index whose weight holds
     that choice. For a draw that names edges, it answers one of them one
     time in 8, each as often as the others. Otherwise it answers a choice
     below the draw's bound, and reads no bit to decide."
    (let [number (numbers next)]
      (fn [n bias]
        (cond
          (= bias :length) (length-choice next n cap-of)
          (and (struct? bias) (has? bias :number)) (number n (get bias :number))
          (struct? bias)
            (let [ws (bias :weights)
                  @c (below next (bias :total))
                  @i 0]
              (while (>= c (get ws i))
                (assign c (- c (get ws i)))
                (assign i (+ i 1)))
              i)
          (edge? next bias) (pick next bias)
          true (below next n)))))

  (defn choosers [seed]
    "A function that makes a chooser for each case, none of which caps a
     length. They read their bits from one SplitMix64 stream, seeded with
     SEED."
    (let [next (stream seed)]
      (fn [] (chooser next))))

  (defn sources [seed count]
    "A function that makes the source of each next random case, whatever
     case came before. Every source it makes takes its choices from one
     SplitMix64 stream, seeded with SEED. Case i of COUNT caps a length of
     span s at s * (i + 1) / COUNT, and i + 1 counts at most COUNT."
    (var made 0)
    (let [t (max 1 count)
          next (stream seed)
          cap-of (fn [s] (scaled s (min made t) t))]
      (fn [&opt _]
        (assign made (+ made 1))
        (source:recording (chooser next cap-of)))))

  {:stream stream
   :below below
   :pick pick
   :chooser chooser
   :choosers choosers
   :sources sources})
