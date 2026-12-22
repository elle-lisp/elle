(elle/epoch 22)
; audited: 2026-12-21
; std/check: the length a random case draws for (draw g lo hi), under the cap of its case, its widths and its edges.
; docs/stdlib/check/lengths.md
;
; The counter-factual: a cap that counts only the cases that pass, a width
; under a cap of 0 for :explain, or a cap whose product wraps at 64 bits each
; still draws lengths from lo to hi, so a test that asked only for lengths in
; range would pass. Each test here names a length the wrong rule cannot draw,
; with bounds wide enough that the seed decides nothing.

(def check ((import "std/check")))

(def hi 1000)
(def zeros (check:array-of (check:constant 0) hi))

(defn cap-of [s i t]
  "The cap of random case I of T for a span S less one, (S * (I + 1)) / T
   rounded up, without a product past 64 bits."
  (let [n (min (+ i 1) t)]
    (+ (* (/ s t) n) (/ (+ (* (mod s t) n) (- t 1)) t))))

; ── the skipped cases count ───────────────────────────────────────────
(let [seen @[]]
  (check:run zeros
             (fn [v]
               (push seen (length v))
               (check:assume (> (length seen) 500))
               true) :depth 0 :trials 1000)
  ; seen holds the case of depth 0, then random case i at index i + 1.
  (assert (= 1500 (length seen)) "500 cases skip, then 1000 pass")
  (assert (all? (fn [j]
                  (let [n (get seen j)]
                    (or (= n hi) (<= n (cap-of hi (- j 1) 1000)))))
                (range 1 1500))
          "each length is hi, or at most the cap of its case")
  (assert (any? (fn [j]
                  (let [n (get seen j)]
                    (and (< 100 n) (< n hi)))) (range 500 600))
          "case 499 counts the cases that skipped: its cap is 500, not 1"))

; ── a draw of one length ──────────────────────────────────────────────
(def fixed (fn [draw] [(draw (check:constant 0) 2 2) (draw 1000)]))
(def plain (fn [draw] [[0 0] (draw 1000)]))
(assert (= (check:sample fixed :seed 3 :count 20)
           (check:sample plain :seed 3 :count 20))
        "a draw whose lo is hi reads nothing from the stream")

; ── the widths at full size ───────────────────────────────────────────
(let [lengths (map (fn [seed]
                     (length (get (check:sample zeros :seed seed :count 1) 0)))
                   (range 200))
      empties (length (filter (fn [n] (= n 0)) lengths))
      tops (length (filter (fn [n] (and (<= 512 n) (< n hi))) lengths))]
  (assert (<= 20 empties 80) "a width of 0, or the edge lo, about one in 4")
  (assert (<= 1 tops 25) "the widest width reaches lengths from 512 on"))

; ── :explain draws at full size ───────────────────────────────────────
(let [seen @[]]
  (check:run zeros
             (fn [v]
               (push seen (length v))
               false) :depth 0 :trials 1000 :shrinks 0 :explain 60)
  (assert (= 0 (get seen 0)) "the case of depth 0 fails")
  (assert (any? (fn [n] (and (< 100 n) (< n hi))) (slice seen 1))
          "a variation draws past the cap of a first random case"))

; ── a cap past 64 bits ────────────────────────────────────────────────
(let [big (bit/shl 1 60)
      @k 0
      @at nil
      boom (fn [_]
             (when (nil? at) (assign at k))
             (error {:error :boom :message "an element"}))
      late (fn [draw]
             (assign k (+ k 1))
             (if (< k 900) 0 (draw boom 0 big)))
      r (check:run late (fn [_] true) :depth 0 :trials 1000 :shrinks 0)
      [c] (r :choices)]
  (assert (= :generator (r :failed-in)) "an element raises")
  ; k counts the case of depth 0 first, so random case i is call i + 2.
  (assert (or (= c big) (<= 1 c (cap-of big (- at 2) 1000)))
          "the length is the edge hi, or under a cap near 0.9 * 2^60"))

; ── a count past 2^31 ─────────────────────────────────────────────────
; With a span of 2^32 under 2^32 + 1 trials, the cap of case i is i + 1, and
; all of it comes from the remainder of the span, so a wrong remainder shows.
; An element past the 2,000th skips the case, so the edge hi never builds.
; The property fails at the 500th call, which ends the run.
(let [t (+ (bit/shl 1 32) 1)
      span (bit/shl 1 32)
      @k 0
      @made 0
      seen @[]
      elem (fn [_]
             (assign made (+ made 1))
             (check:assume (<= made 2000))
             0)
      g (fn [draw]
          (assign k (+ k 1))
          (assign made 0)
          [k (draw elem 0 span)])]
  (check:run g
             (fn [[at xs]]
               (push seen [at (length xs)])
               (< at 500)) :depth 0 :trials t :shrinks 0)
  (assert (all? (fn [[at n]] (<= n (cap-of span (- at 2) t))) (rest seen))
          "each length is at most the cap of its case")
  (assert (any? (fn [[_ n]] (> n 100)) seen) "and the cap grows with the case"))

(println "check-lengths: all tests passed")
