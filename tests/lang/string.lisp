(elle/epoch 22)
; audited: 2026-12-05
; A @string reads, writes and grows by grapheme cluster, and every string operation takes one.
; docs/strings.md

; ============================================================================
; @string literals and constructors
; ============================================================================

(assert (string? @"hello") "@string literal is @string")
(assert (string? @"") "empty @string literal is @string")
(assert (string? (@string)) "@string constructor creates @string")
(assert (= (freeze (@string "hé" (bytes 108 108) (@bytes 111))) "héllo")
        "@string joins strings and bytes that hold UTF-8")
(assert (= (freeze (@string @"a" "b")) "ab") "@string takes an @string")
(assert (= (freeze (@string "a" "b" "c")) "abc") "@string joins its strings")
(assert (= (length (@string)) 0) "@string with no argument is empty")

; An @string holds valid UTF-8, so no constructor builds one from other bytes.
(defn build-error [& parts]
  (let [[ok? result] (protect (apply @string parts))]
    (if ok? :no-error (get result :error))))
(assert (= (build-error (bytes 255)) :encoding-error)
        "bytes that are not UTF-8 build no @string")
(assert (= (build-error (bytes 195)) :encoding-error)
        "half a code point builds no @string")
(assert (= (build-error 72) :type-error) "a byte integer is not text")

; ============================================================================
; @string predicates
; ============================================================================

(assert (string? @"hello") "string? true for @string")
(assert (string? "hello") "string? true for string")

; ============================================================================
; @string length
; ============================================================================

(assert (= (length @"hello") 5) "length of @\"hello\"")
(assert (= (length @"") 0) "length of empty buffer")

; ============================================================================
; @string empty predicate
; ============================================================================

(assert (empty? @"") "empty? true for empty @string")
(assert (not (empty? @"hello")) "empty? false for non-empty @string")

; ============================================================================
; @string get
; ============================================================================

; @string get returns grapheme cluster as string, not byte
(assert (= (get @"hello" 0) "h") "get @\"hello\" 0")
(assert (= (get @"hello" 2) "l") "get @\"hello\" 2")
(assert (= (get @"hello" 4) "o") "get @\"hello\" 4")
(assert (= (get @"hello" 100) nil) "get out of bounds returns nil")
(assert (= (get @"hello" 100 99) 99) "get with default")

; ============================================================================
; @string put
; ============================================================================

(let [[ok? _] (protect ((fn () (put @"hello" 10 "x"))))]
  (assert (not ok?) "put out of bounds errors"))
(assert (= (freeze (block (def @s @"hello")
                     (put s -1 "x")
                     s)) "hellx") "put negative index wraps")
(let [[ok? _] (protect ((fn () (put @"" 0 "x"))))]
  (assert (not ok?) "put on empty @string errors"))

; ============================================================================
; @string grapheme-consistent indexing
; ============================================================================

; length counts grapheme clusters, not bytes
(assert (= (length @"café") 4) "length @\"café\" is 4 graphemes, not 5 bytes")
(assert (= (length @"🎉🎊") 2) "length of emoji @string is grapheme count")
(assert (= (length @"naïve") 5)
        "length @\"naïve\" counts combining sequence as one grapheme")

; put replaces grapheme cluster at the given position
(let [s @"café"]
  (put s 3 "E")
  (assert (= (freeze s) "cafE") "put replaces grapheme at index 3"))

(let [s @"hello"]
  (put s 0 "H")
  (assert (= (freeze s) "Hello") "put replaces first grapheme"))

(let [s @"hello"]
  (put s 4 "O")
  (assert (= (freeze s) "hellO") "put replaces last grapheme"))

; put accepts multi-byte replacement string
(let [s @"cafe"]
  (put s 3 "é")
  (assert (= (freeze s) "café") "put can replace with multi-byte grapheme"))

; round-trip: get then put restores original
(let [s @"café"]
  (let [g (get s 3)]
    (put s 3 "E")
    (put s 3 g)
    (assert (= (freeze s) "café") "get/put round-trip preserves original value")))

; put type errors
(let [[ok? _] (protect ((fn () (put @"hello" 0 88))))]
  (assert (not ok?) "put @string rejects integer value"))
(let [[ok? _] (protect ((fn () (put @"hello" "a" "b"))))]
  (assert (not ok?) "put @string rejects non-integer index"))

; put bounds errors, with a string as the value
(let [[ok? _] (protect ((fn () (put @"hello" 10 "x"))))]
  (assert (not ok?) "put out of bounds errors (new)"))
(assert (= (freeze (block (def @s2 @"hello")
                     (put s2 -1 "x")
                     s2)) "hellx") "put negative index wraps (new)")
(let [[ok? _] (protect ((fn () (put @"" 0 "x"))))]
  (assert (not ok?) "put on empty @string errors (new)"))

; ============================================================================
; @string pop
; ============================================================================

(assert (= (block (def @b @"hi")
             (pop b)) "i") "pop returns last grapheme as string")
(assert (= (block (def @b @"café")
             (pop b)) "é") "pop returns last multibyte grapheme")
(let [[ok? _] (protect ((fn ()
                          (begin
                            (def @b @"")
                            (pop b)))))]
  (assert (not ok?) "pop on empty @string errors"))

; ============================================================================
; @string push
; ============================================================================

(assert (string? (block (def @b @"hi")
                   (push b "!")
                   b)) "push returns @string")
(assert (= (freeze (block (def @b @"hi")
                     (push b "!")
                     b)) "hi!") "push appends string to @string")
(assert (= (freeze (block (def @b @"café")
                     (push b "x")
                     b)) "caféx") "push appends to multibyte @string")
(let [[ok? _] (protect ((fn ()
                          (begin
                            (def @b @"hi")
                            (push b 33)))))]
  (assert (not ok?) "push rejects integer for @string"))

; ============================================================================
; @string append
; ============================================================================

(assert (string? (block (def @b @"hello")
                   (append b @" world")
                   b)) "append returns @string")

; ============================================================================
; @string concat
; ============================================================================

(assert (string? (concat @"hello" @" world")) "concat returns @string")

; ============================================================================
; @string roundtrip conversions
; ============================================================================

(assert (= (freeze (thaw "hello")) "hello") "freeze/thaw string roundtrip")
(assert (= (freeze @"hello") "hello") "freeze @string literal")

; ============================================================================
; @string insert
; ============================================================================

; An index counts graphemes, and the value is one grapheme, as put takes it.
(defn edit-error [f]
  (let [[ok? result] (protect (f))]
    (if ok? :no-error (get result :error))))
(let [b @"hllo"]
  (assert (identical? (insert b 1 "e") b) "insert answers the @string")
  (assert (= (freeze b) "hello") "insert adds a grapheme at an index"))
(let [b @"é👋🏽"]
  (insert b 1 "x")
  (assert (= (freeze b) "éx👋🏽") "insert counts graphemes, not bytes")
  (insert b 3 "!")
  (assert (= (freeze b) "éx👋🏽!") "insert at the length appends"))
(let [b @"ab"]
  (assert (= (edit-error (fn [] (insert b 1 101))) :type-error)
          "insert takes text, not a byte")
  (assert (= (edit-error (fn [] (insert b 1 "xy"))) :argument-error)
          "insert refuses two graphemes")
  (assert (= (edit-error (fn [] (insert b 1 "\u{301}"))) :argument-error)
          "insert refuses a mark that joins the grapheme before it")
  (assert (= (edit-error (fn [] (insert @"x🇸🇫" 1 "🇺"))) :argument-error)
          "insert refuses an indicator that pairs with the one after it")
  (assert (= (freeze b) "ab") "a refused insert leaves the @string unchanged")
  (insert b 9 "c")
  (assert (= (freeze b) "abc") "insert past the length appends, as on an @array"))

; ============================================================================
; @string remove
; ============================================================================

(let [b @"hello"]
  (assert (identical? (remove b 1) b) "remove answers the @string")
  (assert (= (freeze b) "hllo") "remove drops one grapheme"))
(let [b @"é👋🏽xy"]
  (remove b 0 2)
  (assert (= (freeze b) "xy") "remove counts graphemes, not bytes"))
(let [b @"ab👋🏽"]
  (remove b 1 9)
  (assert (= (freeze b) "a") "remove stops at the end"))

; ============================================================================
; @string popn
; ============================================================================

(let [b @"héllo👋🏽"]
  (def tail (popn b 2))
  (assert (= (type-of tail) :@string) "popn answers an @string")
  (assert (= (freeze tail) "o👋🏽")
          "popn takes the last graphemes, not bytes")
  (assert (= (freeze b) "héll") "popn leaves the graphemes before them"))
(let [b @"é"]
  (assert (= (freeze (popn b 5)) "é") "popn stops at the start")
  (assert (= (freeze b) "") "popn may empty the @string"))

; ============================================================================
; String operations on @strings
; ============================================================================

(assert (string/contains? @"hello world" "world") "@string contains substring")
(assert (not (string/contains? @"hello" "xyz"))
        "@string doesn't contain substring")

(assert (string/starts-with? @"hello" "he") "@string starts with prefix")
(assert (not (string/starts-with? @"hello" "lo"))
        "@string doesn't start with suffix")

(assert (string/ends-with? @"hello" "lo") "@string ends with suffix")
(assert (not (string/ends-with? @"hello" "he"))
        "@string doesn't end with prefix")

(assert (= (string/index @"hello" "l") 2) "@string index of substring")
(assert (= (string/index @"hello" "z") nil) "@string index not found")

(assert (= (freeze (slice @"hello" 1 4)) "ell") "slice of @string")

(assert (string? (string/upcase @"hello")) "upcase @string returns @string")
(assert (string? (string/downcase @"HELLO")) "downcase @string returns @string")

(assert (string? (string/trim @"  hello  ")) "trim @string returns @string")

(assert (= (get @"hello" 1) "e") "get on @string returns e")

; ============================================================================
; @string split
; ============================================================================

(assert (= (length (string/split @"a,b,c" ",")) 3)
        "split @string returns 3 parts")

; ============================================================================
; @string replace
; ============================================================================

(assert (string? (string/replace @"hello" "l" "L"))
        "replace on @string returns @string")

; ============================================================================
; Concat on lists
; ============================================================================

(assert (= (length (concat (list 1 2) (list 3 4))) 4) "concat lists length")
(assert (= (length (concat (list) (list 1 2))) 2) "concat with empty list")

; Verify original lists unchanged
(assert (= (let [a (list 1 2)]
             (let [b (concat a (list 3 4))]
               (list (length a) (length b)))) (list 2 4))
        "concat doesn't modify original lists")
