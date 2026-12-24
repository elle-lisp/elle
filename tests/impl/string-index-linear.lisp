(elle/epoch 22)
; audited: 2026-12-24
; A loop that reads a string at every grapheme index takes linear time, measured against the same loop over an array.
; docs/impl/graphemes.md
; docs/testing.md
;
; The counter-factual is a read that segments from the first byte, whose loop
; costs the square of the length. At 8,000 graphemes that is over a hundred
; times the array's loop, so the multiple is slack and not a budget.
;
; A lookup built on the first read of a text would pass every loop here but
; the walk by `rest`, where each view is a new text with one read in it.

(def r ((import "std/ratchet")))

(def n 8000)
(def texts
  [["ASCII" (string/repeat "a" n)] ["two-byte letters" (string/repeat "é" n)]
   ["emoji" (string/repeat "👋🏽" n)]
   ["mixed text" (string/repeat "ab—é\r\n👨‍👩‍👧 " 1000)]])

(defn each-index [read]
  "A loop that calls READ on its subject and each index in turn."
  (fn [xs count]
    (let [@i 0]
      (while (< i count)
        (read xs i)
        (assign i (inc i))))))

(defn linear? [what walk subject control]
  (def count (length control))
  (def [base measured]
    (r:best-of 3 (fn [] (walk control count)) (fn [] (walk subject count))))
  (assert (< measured (* 32 base))
          (string what " must be linear; it took " measured "s against " base
                  "s over the same graphemes as an array")))

(def reads
  [["get" (each-index (fn [xs i] (get xs i)))]
   ["get from the end" (each-index (fn [xs i] (get xs (- -1 i))))]
   ["a call" (each-index (fn [xs i] (xs i)))]
   ["nth" (each-index (fn [xs i] (nth i xs)))]
   ["slice" (each-index (fn [xs i] (slice xs i (+ i 1))))]
   ["length" (each-index (fn [xs i] (length xs)))]])

(each [kind text] in texts
  (def graphemes (->array text))
  (each [what walk] in reads
    (linear? (string what " over " kind) walk text graphemes)
    (linear? (string what " over an @string of " kind) walk (thaw text)
             graphemes)))

; ── A search from each index ─────────────────────────────────────────
; Each search finds its needle at once, so the loop measures the two index
; conversions a search makes and no scan.

(each [kind text] in texts
  (def graphemes (->array text))
  (def needle (get graphemes 0))
  (def count (length graphemes))
  (def [base measured]
    (r:best-of 3
               (fn []
                 (let [@i 0]
                   (while (< i count)
                     (slice graphemes i (+ i 1))
                     (assign i (inc i)))))
               (fn []
                 (let [@i 0]
                   (while (and i (< i count))
                     (let [at (string/find text needle i)]
                       (assign i (if at (inc at) nil))))))))
  (assert (< measured (* 32 base))
          (string "string/find over " kind " must be linear; it took " measured
                  "s against " base "s")))

; ── A write between reads ────────────────────────────────────────────
; ASCII stays ASCII under these writes, so what the reads know survives.

(def put-and-get
  (each-index (fn [xs i]
                (put xs i "b")
                (get xs i))))
(def push-and-length
  (each-index (fn [xs _]
                (push xs "c")
                (length xs))))
(def ascii (string/repeat "a" n))
(linear? "put and get on an @string of ASCII" put-and-get (thaw ascii)
         (thaw (->array ascii)))
(linear? "push and length on an @string of ASCII" push-and-length (thaw ascii)
         (thaw (->array ascii)))

; ── A walk by rest ───────────────────────────────────────────────────

(defn walk-by-rest [read]
  (fn [text]
    (let [@left text]
      (while (not (empty? left))
        (read left)
        (assign left (rest left))))))

(each [kind text] in texts
  (each [what read] in [["get" (fn [v] (get v 0))]
                        ["get of the next" (fn [v] (get v 1))]
                        ["a slice" (fn [v] (slice v 0 1))]
                        ["length" (fn [v] (length v))]]
    (def [base measured]
      (r:best-of 3 (fn [] ((walk-by-rest first) text))
                 (fn [] ((walk-by-rest read) text))))
    (assert (< measured (* 16 base))
            (string what " at each step of a walk by rest over " kind
                    " must be linear; it took " measured "s against " base
                    "s with first"))))

(println "string-index-linear: ok")
