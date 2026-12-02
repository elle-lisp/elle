(elle/epoch 22)
; audited: 2026-12-01
; describe on a string: the preview stops at a grapheme boundary, and the count agrees with its label.
; docs/strings.md

; Each subject puts a prefix before multibyte text, so a cut at byte 20 lands
; inside a character. The counter-factual cut at byte 20 panics on these, and
; counted bytes under the label "chars".

(defn preview [kind shown count unit]
  "The text describe answers for a string of `kind` whose preview is `shown`."
  (string "<" kind " \"" shown "\" (" count " " unit ")>"))

(assert (= (describe (string/repeat "é" 5))
           (preview "string" "ééééé" 5 "graphemes"))
        "describe counts a string's graphemes, not its bytes")

(assert (= (describe (string/repeat "é" 20))
           (preview "string" (string/repeat "é" 20) 20 "graphemes"))
        "a string of 20 graphemes shows whole, though it holds 40 bytes")

(assert (= (describe (string "a" (string/repeat "é" 40)))
           (preview "string" (string "a" (string/repeat "é" 19) "...") 41
                    "graphemes"))
        "a two-byte character across byte 20 stays whole in the preview")

; A four-byte character puts byte 20 at three different places inside it.
(each prefix in ["a" "ab" "abc"]
  (let [n (length prefix)]
    (assert (= (describe (string prefix (string/repeat "😀" 30)))
               (preview "string"
                        (string prefix (string/repeat "😀" (- 20 n)) "...")
                        (+ n 30) "graphemes"))
            (string "a four-byte character after " n " bytes stays whole"))))

; One cluster of two code points: a cut on a code point boundary still splits it.
(assert (= (describe (string "a" (string/repeat "👋🏽" 25)))
           (preview "string" (string "a" (string/repeat "👋🏽" 19) "...") 26
                    "graphemes"))
        "the preview cuts between grapheme clusters, not inside one")

(assert (= (describe (@string "a" (string/repeat "é" 40)))
           (preview "@string" (string "a" (string/repeat "é" 19) "...") 81
                    "bytes"))
        "an @string's preview holds no replacement character, and counts bytes")
