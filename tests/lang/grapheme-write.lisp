(elle/epoch 22)
; audited: 2026-12-05
;; put and push on a string or @string keep its grapheme sequence, and string/joins? answers the push question.
;; docs/strings.md

(defn write-error [f]
  (let [[ok? result] (protect (f))]
    (if ok? :no-error (get result :error))))

; ============================================================================
; string/joins?: does the first grapheme of a value join the last of a string
; ============================================================================

(assert (string/joins? "\r" "\n") "LF joins a CR before it")
(assert (not (string/joins? "a" "\r\n")) "a CRLF starts a grapheme")
(assert (string/joins? "👨" "\u{200D}👩") "a ZWJ joins the emoji before it")
(assert (string/joins? "👨\u{200D}" "👩") "an emoji joins a ZWJ sequence")
(assert (string/joins? "👋" "🏽") "a skin-tone modifier joins its base")
(assert (string/joins? "क्" "ष") "a consonant joins a conjunct's virama")
(assert (string/joins? "🇺🇸🇫" "🇷")
        "an indicator pairs with an odd indicator")
(assert (not (string/joins? "🇺🇸🇫🇷" "🇩"))
        "two whole flags take no indicator")
(assert (not (string/joins? "e\u{301}" "")) "an empty value joins nothing")
(assert (string/joins? @"e" @"\u{301}") "both sides may be @strings")
(def mark @"\u{301}")
(assert (string/joins? mark mark) "an @string may be read on both sides at once")
(assert (= (write-error (fn [] (string/joins? 1 "a"))) :type-error)
        "the string side must be a string")
(assert (= (write-error (fn [] (string/joins? "a" :b))) :type-error)
        "the value side must be a string")

; ============================================================================
; push: the value must not join the last grapheme
; ============================================================================

(assert (= (push "a" "\r\n") "a\r\n") "push appends a CRLF after a letter")
(assert (= (length (push "a" "\r\n")) 2) "the CRLF is a grapheme of its own")
(assert (= (push "ab" "") "ab") "push of an empty string adds nothing")
(assert (= (push "" "\u{301}") "\u{301}") "a mark starts an empty string")
(assert (= (write-error (fn [] (push "a\r" "\n"))) :argument-error)
        "push refuses an LF after a CR")
(assert (= (write-error (fn [] (push "🇺" "🇸"))) :argument-error)
        "push refuses the second half of a flag")

(def text @"a\r")
(assert (= (write-error (fn [] (push text "\n"))) :argument-error)
        "push refuses an LF after a CR in an @string")
(assert (= (freeze text) "a\r") "a refused push leaves the @string unchanged")
(assert (= (write-error (fn [] (push mark mark))) :argument-error)
        "push refuses an @string that joins itself")
(assert (= (freeze mark) "\u{301}") "a refused self-push leaves it unchanged")
(push text "b")
(assert (= (freeze text) "a\rb") "push appends a value that starts a grapheme")

; ============================================================================
; put: one grapheme in, one grapheme at the same index
; ============================================================================

(def family "👨‍👩‍👧‍👦")
(assert (= (put "a\r\nb" 1 "x") "axb") "put replaces a whole CRLF")
(assert (= (put "abc" 1 family) (string "a" family "c"))
        "put takes a ZWJ sequence as one grapheme")
(assert (= (put "abc" -1 "z") "abz") "put counts a negative index from the end")
(assert (= (write-error (fn [] (put "a\nb" 0 "\r"))) :argument-error)
        "put refuses a CR that joins the LF after it")
(assert (= (write-error (fn [] (put "क्ab" 1 "ष"))) :argument-error)
        "put refuses a consonant that joins the conjunct before it")
(assert (= (write-error (fn [] (put "ab" 0 "\r\n\r\n"))) :argument-error)
        "put refuses two CRLFs")

(def word @"x🇸🇫")
(assert (= (write-error (fn [] (put word 0 "🇺"))) :argument-error)
        "put refuses an indicator that pairs with the next")
(assert (= (write-error (fn [] (put word 1 "\u{301}"))) :argument-error)
        "put refuses a mark into an @string")
(assert (= (freeze word) "x🇸🇫")
        "a refused put leaves the @string unchanged")
(put word 1 "🇺🇸")
(assert (= (freeze word) "x🇺🇸") "put swaps one flag for another in place")
(assert (= (write-error (fn [] (put word 0 7))) :type-error)
        "put refuses a value that is not a string")
