(elle/epoch 22)
; audited: 2026-12-05
; A walk over a string or an @string by each, map or filter takes linear time, and the two kinds cost the same.
; docs/strings.md
;
; each, map and filter step through a string or an @string by a byte offset,
; and a pass reads one grapheme. The counter-factual is a walk by index: `get`
; on a string is
; `segment::graphemes(s, gen).nth(i)`, which segments from the first byte, so
; the walk costs the square of the length. At 24,000 graphemes that walk takes
; seconds, where the linear walk takes milliseconds.
;
; The control walks the same graphemes out of an array, where `get` is O(1),
; and the ratchet's best-of times both. A pass over the string builds a
; grapheme where a pass over the array builds nothing, so the
; multiple is slack, not a budget; the index walk lands two orders of magnitude
; past it. docs/testing.md holds the argument.

(def r ((import "std/ratchet")))

(def text (string/repeat "ab  c\n" 4000))
(def graphemes (->array text))
(def mutable-text (thaw text))
(assert (= (length graphemes) 24000) "the text holds 24,000 graphemes")

(defn spaces-by-each [xs]
  (var k 0)
  (each g in xs
    (when (= g " ") (assign k (inc k))))
  k)
(defn spaces-by-map [xs]
  (length (filter (fn [hit] hit) (map (fn [g] (= g " ")) xs))))
(defn spaces-by-filter [xs]
  (length (filter (fn [g] (= g " ")) xs)))

(each walk in [spaces-by-each spaces-by-map spaces-by-filter]
  (assert (= (walk text) 8000) "the walk over the string counts every space")
  (assert (= (walk mutable-text) 8000)
          "the walk over the @string counts every space")
  (assert (= (walk graphemes) 8000) "the walk over the array counts every space"))

(defn linear? [what walk subject]
  (def [control measured]
    (r:best-of 5 (fn [] (walk graphemes)) (fn [] (walk subject))))
  (assert (< measured (* 32 control))
          (string what " over " (type-of subject) " must be linear; it took "
                  measured "s against " control
                  "s over the same graphemes as an array")))

(each subject in [text mutable-text]
  (linear? "each" spaces-by-each subject)
  (linear? "map" spaces-by-map subject)
  (linear? "filter" spaces-by-filter subject))

; An @string differs from a string only in that it changes, so a walk over one
; costs what the same walk over the string costs. The counter-factual is a read
; that checks the whole @string as UTF-8 for every grapheme. Against the string
; walk it costs three times at 24,000 graphemes and twelve at 96,000, so this
; gate walks a text long enough for the square to show.
(def long-text (string/repeat "ab  c\n" 16000))
(def long-mutable (thaw long-text))
(defn as-cheap? [what walk]
  (def [control measured]
    (r:best-of 5 (fn [] (walk long-text)) (fn [] (walk long-mutable))))
  (assert (< measured (* 3 control))
          (string what
                  " over an @string must cost what it costs over a string; it took "
                  measured "s against " control "s")))

(as-cheap? "each" spaces-by-each)
(as-cheap? "map" spaces-by-map)
(as-cheap? "filter" spaces-by-filter)

(println "string-walk-linear: ok")
