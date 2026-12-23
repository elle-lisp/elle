(elle/epoch 22)
; audited: 2026-12-23
; reverse of a string or an @string takes time linear in its length, measured against an array of the same graphemes.
; docs/strings.md
; docs/testing.md
;
; The counter-factual is a walk by index from the end: `get` on a string
; segments from the first byte, so the walk costs the square of the length.
; A run of flags guards the other square. A grapheme read backwards from the
; end of such a run counts every indicator before it, so a reversal that steps
; back through the text is linear on letters and quadratic on flags.
;
; The control reverses the same graphemes in an array, where `get` is O(1).

(def r ((import "std/ratchet")))

(defn linear? [what text]
  (def graphemes (->array text))
  (assert (= (length graphemes) 8000) (string what " holds 8,000 graphemes"))
  (assert (= (->array (reverse text)) (reverse graphemes))
          (string what " reverses as its array does"))
  (def [control measured]
    (r:best-of 3 (fn [] (reverse graphemes)) (fn [] (reverse text))))
  (assert (< measured (* 8 control))
          (string "reverse of " what " must be linear; it took " measured
                  "s against " control "s for the same graphemes as an array")))

(def letters (string/repeat "ab  c\n\t." 1000))
(def flags (string/repeat "🇺🇸" 8000))
(linear? "letters" letters)
(linear? "an @string of letters" (thaw letters))
(linear? "flags" flags)

(println "reverse-string-linear: ok")
