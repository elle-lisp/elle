(elle/epoch 22)
; audited: 2026-12-23
; reverse of a string undoes itself and keeps each grapheme whole, on text drawn to make its graphemes meet.
; docs/strings.md
; docs/stdlib/check.md
;
; The trap: check:string draws mostly letters, and a reversal that forgets the
; joiners a text already holds passes thousands of its cases. So `seams` draws
; each break class as often as any other, and a joiner one time in four. The
; covers fail the run when the cases that tell such a reversal apart go away.

(def check ((import "std/check")))

(def joiner "\u{2060}")

(def seams
  (check:map string/from-codepoints
             (check:array-of (check:one-of
                               [(check:codepoint :cr :lf :control :extend :zwj
                                  :spacing-mark :prepend :regional-indicator :l
                                  :v :t :lv :lvt :extended-pictographic
                                  :incb-consonant :incb-linker :other)
                                (check:constant 0x2060)] :weights [3 1]) 8)))

(defn trade-places? [graphemes gap]
  "Whether two of GRAPHEMES, GAP places apart, would join the other way round."
  (let [@hit false
        @i gap]
    (while (< i (length graphemes))
      (when (string/joins? (get graphemes i) (get graphemes (- i gap)))
        (assign hit true))
      (assign i (inc i)))
    hit))

(defn joiner-between? [graphemes]
  "Whether one joiner stands between two that would join the other way round."
  (let [@hit false
        @i 2]
    (while (< i (length graphemes))
      (when (and (= (get graphemes (dec i)) joiner)
                 (string/joins? (get graphemes i) (get graphemes (- i 2))))
        (assign hit true))
      (assign i (inc i)))
    hit))

(defn without-joiners [graphemes]
  (filter (fn [g] (not (= g joiner))) graphemes))

(defn undoes-itself? [s]
  (let [graphemes (->array s)]
    (check:cover 3 (trade-places? graphemes 1) :parted)
    (check:cover 0.5 (joiner-between? graphemes) :held))
  (= (reverse (reverse s)) s))

(defn whole? [s]
  "Whether the graphemes of S come back whole, in the opposite order."
  (= (without-joiners (->array (reverse s)))
     (reverse (without-joiners (->array s)))))

(defn spare? [s]
  "Whether S gets no joiner it does not need."
  (let [graphemes (->array s)]
    (check:assume (not (string/contains? s joiner)))
    (check:assume (not (trade-places? graphemes 1)))
    (= (->array (reverse s)) (reverse graphemes))))

(check:assert seams undoes-itself? :trials 2000)
(check:assert seams whole? :trials 2000)
(check:assert (check:string 8) spare? :trials 500)

(defn same-as-string? [s]
  "Whether an @string reverses as its text does, into an @string of its own.
   A joiner joins nothing, so the push that tells the two apart never raises."
  (let* [subject (thaw s)
         answer (reverse subject)]
    (and (= (type-of answer) :@string) (= (freeze answer) (reverse s))
         (= (push answer joiner) (thaw (string (reverse s) joiner)))
         (= (freeze subject) s))))
(check:assert seams same-as-string?)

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
