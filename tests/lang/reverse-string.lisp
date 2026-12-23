(elle/epoch 22)
; audited: 2026-12-23
; reverse of a string keeps each grapheme whole and undoes itself, for every pair of UAX #29 classes that can meet.
; docs/strings.md
;
; The counter-factual is a reversal that concatenates the graphemes and stops
; there. It passes on text whose neighbors never join, such as whole emoji and
; whole flags, and loses a boundary the first time a CR lands before an LF. So
; the words below are every short run of the classes, not a list of examples.

(def joiner "\u{2060}")

; One letter for each way a code point meets its neighbors, and the joiner.
; U+0300 is an InCB Extend, U+094D a linker, and U+200C neither.
(def letters
  [0x61 0x1F600 0x915 0xAC00 0xAC01 0x1100 0x1161 0x11A8 0x1F1E6 0x600 0x0A 0x0D
   0x01 0x300 0x94D 0x200C 0x200D 0x903 0x2060])

; Longer runs, where a joiner stands beside another or a flag has a third half.
(def crossing [0x61 0x0A 0x0D 0x1F1E6 0x2060])

(defn without-joiners [graphemes]
  "The graphemes without the joiners among them."
  (filter (fn [g] (not (= g joiner))) graphemes))

(defn reversed [xs]
  "XS, an array, in the opposite order, by a walk of its own."
  (let [out @[]
        @i (dec (length xs))]
    (while (>= i 0)
      (push out (get xs i))
      (assign i (dec i)))
    (freeze out)))

(defn crosses? [graphemes]
  "Whether two neighbors of GRAPHEMES join when they stand side by side."
  (let [@hit false
        @i 1]
    (while (< i (length graphemes))
      (when (string/joins? (get graphemes (dec i)) (get graphemes i))
        (assign hit true))
      (assign i (inc i)))
    hit))

(defn check-word [points]
  (let* [s (string/from-codepoints points)
         r (reverse s)
         back (reversed (->array s))]
    (assert (= (reverse r) s)
            (string "reversing twice gives back code points " points))
    (assert (= (without-joiners (->array r)) (without-joiners back))
            (string "each grapheme stays whole in code points " points))
    (unless (or (crosses? back) (string/contains? s joiner))
      (assert (= (->array r) back)
              (string "no joiner where none is needed in code points " points)))))

(defn walk [alphabet depth word]
  "Check WORD, and WORD with each run of DEPTH letters or fewer after it."
  (check-word word)
  (when (> depth 0)
    (each point in alphabet
      (walk alphabet (dec depth) (push word point)))))

(walk letters 3 [])
(walk crossing 5 [])

; ── What a reader sees ───────────────────────────────────────────────

(assert (= (reverse "a\n\r") "\r\u{2060}\na") "a joiner parts a CR and an LF")
(assert (= (reverse "\u{301}e") "e\u{2060}\u{301}")
        "a joiner parts a letter and a mark that led the text")
(assert (= (reverse "🇺🇸🇫") "🇫\u{2060}🇺🇸")
        "a joiner parts a lone indicator and the flag after it")
(assert (= (reverse "🇺🇸🇫🇷") "🇫🇷🇺🇸")
        "whole flags take no joiner")
(assert (= (reverse "नमस्ते") "स्तेमन")
        "conjuncts that do not meet take no joiner")

; ── Joiners the text already holds ───────────────────────────────────

(assert (= (reverse "a\u{2060}b") "b\u{2060}a")
        "a joiner between letters is a grapheme like another")
(assert (= (reverse "\r\u{2060}\n") "\n\r")
        "a joiner that parts a CR and an LF goes when they change places")
(assert (= (reverse "\n\u{2060}\r") "\r\u{2060}\u{2060}\n")
        "a joiner of the text's own stays beside the one reverse adds")

; ── The kind of the answer ───────────────────────────────────────────

(def subject @"a\n\r")
(def answer (reverse subject))
(assert (= (type-of answer) :@string) "an @string reverses to an @string")
(assert (= (freeze answer) "\r\u{2060}\na") "with the same graphemes")
(assert (= (freeze subject) "a\n\r") "and the subject stays as it was")
(push answer "z")
(assert (= (freeze subject) "a\n\r") "the answer shares nothing with it")
