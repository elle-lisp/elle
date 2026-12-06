(elle/epoch 22)
; audited: 2026-12-06
; insert, remove and popn edit an @string by grapheme, and insert takes one grapheme as put does.
; docs/strings.md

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
