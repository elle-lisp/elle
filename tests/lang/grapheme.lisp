(elle/epoch 22)
; audited: 2026-12-05
;; Grapheme cluster canaries: the cluster counts the embedded Unicode segmentation tables produce.
;; docs/strings.md
;;
;; length, get, slice, reverse and the byte-offset reads string/grapheme-at
;; and string/grapheme-end count UAX #29 extended grapheme clusters, so the Unicode segmentation tables are part of the language
;; definition. These asserts pin the exact cluster counts the embedded
;; tables produce for the constructs Unicode has revised most often:
;; emoji ZWJ sequences, regional indicators, and Indic conjuncts.
;; When one of these asserts fails, the segmentation tables changed;
;; review the unicode-segmentation pin in Cargo.toml, these counts,
;; and docs/strings.md together.

; ============================================================================
; CRLF (rule GB3: CR x LF never splits)
; ============================================================================

; lib/irc.lisp strips a line terminator by dropping one trailing grapheme; that
; is sound only while CRLF is a single cluster.
(assert (= (length "\r\n") 1) "CRLF is one grapheme cluster")
(assert (= (length "a\r\nb") 3) "embedded CRLF counts as one cluster")
(assert (= (get "a\r\nb" 1) "\r\n") "get returns the whole CRLF cluster")
(assert (= (slice "hi\r\n" 0 (dec (length "hi\r\n"))) "hi")
        "dropping the final grapheme removes the whole CRLF")

; ============================================================================
; Emoji modifiers and ZWJ sequences
; ============================================================================

(assert (= (length "👋🏽") 1) "skin-tone modifier joins its base")
(assert (= (string/size-of "👋🏽") 8) "modifier sequence is 8 UTF-8 bytes")
(assert (= (length "👨‍👩‍👧‍👦") 1)
        "family ZWJ sequence is one cluster")
(assert (= (get "a👨‍👩‍👧‍👦b" 1) "👨‍👩‍👧‍👦")
        "get returns the whole ZWJ sequence")
(assert (= (length "🏳️‍🌈") 1)
        "flag + VS16 + ZWJ + rainbow is one cluster")
(assert (= (reverse "ab👨‍👩‍👧‍👦") "👨‍👩‍👧‍👦ba")
        "reverse keeps ZWJ sequences intact")

; ============================================================================
; Regional indicators
; ============================================================================

(assert (= (length "🇺🇸") 1) "one flag is one cluster")
(assert (= (length "🇺🇸🇫🇷") 2)
        "adjacent flags pair into two clusters")
(assert (= (get "🇺🇸🇫🇷" 1) "🇫🇷")
        "cluster boundaries fall between flag pairs")

; ============================================================================
; Indic conjuncts (rule GB9c, present since Unicode 15.1)
; ============================================================================

(assert (= (length "क्ष") 1)
        "KA + virama + SSA forms one conjunct cluster")
(assert (= (length "नमस्ते") 3)
        "namaste segments into three clusters")
(assert (= (get "नमस्ते" 2) "स्ते")
        "conjunct plus vowel sign is the final cluster")

; ============================================================================
; Decomposed combining marks
; ============================================================================

; The e below is followed by U+0301 COMBINING ACUTE ACCENT (not precomposed).
(assert (= (string/size-of "é") 3) "decomposed e + combining acute is 3 bytes")
(assert (= (length "é") 1) "combining mark joins its base")

; ============================================================================
; Reads by byte offset: an offset anywhere inside a cluster reads that cluster
; ============================================================================

(assert (= (string/grapheme-at "a\r\nb" 2) "\r\n")
        "an offset at the LF of a CRLF reads the whole CRLF")
(assert (= (string/grapheme-end "a\r\nb" 2) 3) "the CRLF ends at byte 3")

(def family "👨‍👩‍👧‍👦")
(assert (= (string/grapheme-at (string "a" family "b") 6) family)
        "an offset inside a ZWJ sequence reads the whole sequence")
(assert (= (string/grapheme-end (string "a" family "b") 6)
           (+ 1 (string/size-of family)))
        "the ZWJ sequence ends after its last code point")

; A regional indicator pairs with the one before it, so an offset in the
; second half of a flag needs the bytes before the offset.
(assert (= (string/grapheme-at "🇺🇸🇫🇷" 4) "🇺🇸")
        "an offset in a flag's second half reads that flag")
(assert (= (string/grapheme-end "🇺🇸🇫🇷" 4) 8)
        "the first flag ends at byte 8")
(assert (= (string/grapheme-at "🇺🇸🇫🇷" 8) "🇫🇷")
        "the second flag starts at byte 8")

(assert (= (string/grapheme-at "नमस्ते" 10) "स्ते")
        "an offset inside a conjunct reads the whole conjunct")

; U+0301 follows the e below, and its two bytes are 1 and 2, so offset 2 falls
; inside a code point.
(def decomposed "e\u{301}x")
(assert (= (string/grapheme-at decomposed 2) "e\u{301}")
        "an offset inside a code point reads its cluster")
(assert (= (string/grapheme-end decomposed 2) 3) "the cluster ends at byte 3")

(def mixed
  (string "a\r\n👋🏽🇺🇸🇫🇷नमस्ते" decomposed family
          "z"))
(def stepped @[])
(var cursor 0)
(while (< cursor (string/size-of mixed))
  (push stepped (string/grapheme-at mixed cursor))
  (assign cursor (string/grapheme-end mixed cursor)))
(assert (= (freeze stepped) (->array mixed))
        "a walk by grapheme-end reads the clusters ->array reads")
(assert (= (string/grapheme-at (thaw mixed) 3) "👋🏽")
        "an @string reads by byte offset as a string does")

(assert (nil? (string/grapheme-at "" 0)) "an empty string holds no grapheme")
(assert (= (string/grapheme-end "" 0) 0) "an empty string ends at 0")

(defn read-error [f]
  (get (last (protect (f))) :error))
(assert (= (read-error (fn [] (string/grapheme-at "ab" -1))) :argument-error)
        "a negative offset is refused")
(assert (= (read-error (fn [] (string/grapheme-end "ab" 1.5))) :type-error)
        "an offset that is not an integer is refused")
(assert (= (read-error (fn [] (string/grapheme-at [1 2] 0))) :type-error)
        "a value that is not a string is refused")
