(elle/epoch 22)
; audited: 2026-12-21
; string/size-of counts bytes, and the code point pair reads and builds a string's scalar values.
; docs/strings.md
; docs/unicode.md
;

(assert (= (string/size-of "hello") 5) "size-of ASCII")
(assert (= (string/size-of "café") 5) "size-of multibyte UTF-8")
(assert (= (string/size-of "🎉") 4) "size-of emoji")
(assert (= (string/size-of "") 0) "size-of empty")

(let [[ok? _] (protect ((fn [] (string/size-of 42))))]
  (assert (not ok?) "size-of type error"))

; string/codepoints
(assert (= (string/codepoints "hello") [104 101 108 108 111])
        "codepoints of ASCII")
(assert (= (string/codepoints "") []) "codepoints of the empty string")
(assert (= (string/codepoints "café") [99 97 102 0xe9])
        "a precomposed e-acute is one code point")
(assert (= (string/codepoints "e\u{301}") [0x65 0x301])
        "a decomposed e-acute is two code points")
(assert (= (length "e\u{301}") 1) "and one grapheme cluster")
(assert (= (string/codepoints "\u{10FFFF}\0") [0x10FFFF 0])
        "the last scalar value, then NUL")
(assert (= (string/codepoints @"hi") [104 105]) "codepoints of an @string")
(assert (= (type-of (string/codepoints @"hi")) :array)
        "an @string answers an immutable array too")

; string/from-codepoints
(assert (= (string/from-codepoints [104 105]) "hi") "from-codepoints of ASCII")
(assert (= (string/from-codepoints []) "") "no code point is the empty string")
(assert (= (string/from-codepoints @[104 105]) "hi") "from an @array")
(assert (= (type-of (string/from-codepoints @[104])) :string)
        "an @array answers an immutable string too")
(assert (= (string/size-of (string/from-codepoints
                             [0x7f 0x80 0x7ff 0x800 0xffff 0x10000])) 15)
        "each code point takes its UTF-8 width: 1, 2, 2, 3, 3 and 4 bytes")
(assert (= (length (string/from-codepoints [0x1F468 0x200D 0x1F469])) 1)
        "three code points that make one grapheme cluster")

; The counter-factual: a pair that counts bytes, or UTF-16 units, passes each
; ASCII assertion above. So does a from-codepoints that drops what it cannot
; encode. The round trips cross each UTF-8 width and both edges of the
; surrogate gap.
(each cps in [[0] [0x7f 0x80] [0x7ff 0x800] [0xD7FF 0xE000] [0xffff 0x10000]
              [0x10ffff] [0x1F468 0x200D 0x1F469] [0x0d 0x0a] [0x301 0x301]]
  (assert (= cps (string/codepoints (string/from-codepoints cps)))
          (string "code points come back from their string: " cps)))
(each s in ["" "naïve" "👨‍👩‍👧" "\r\n" "नमस्ते"
            "🇺🇸🇫🇷"]
  (assert (= s (string/from-codepoints (string/codepoints s)))
          (string "a string comes back from its code points: " s)))

(defn failure [f x]
  (let [[ok? err] (protect (f x))]
    (if ok? :no-error (err :error))))

(each bad in [[0xD800] [0xDFFF] [0x110000] [-1] [97 0xD800] @[0xDBFF]]
  (assert (= :argument-error (failure string/from-codepoints bad))
          (string "from-codepoints refuses what is no scalar value: " bad)))
(each bad in [["a"] [97.0] [nil] [97 :b] [[97]]]
  (assert (= :type-error (failure string/from-codepoints bad))
          (string "from-codepoints takes integers alone: " bad)))
(each bad in ["ab" 97 nil '(97) :ab]
  (assert (= :type-error (failure string/from-codepoints bad))
          (string "from-codepoints takes an array: " bad)))
(each bad in [42 :ab [104] nil '("a")]
  (assert (= :type-error (failure string/codepoints bad))
          (string "codepoints takes a string: " bad)))

(println "prim-string: all tests passed")
