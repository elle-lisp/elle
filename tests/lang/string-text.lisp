(elle/epoch 22)
; audited: 2026-12-14
;; Every argument a string operation reads as text takes an @string as well as a string.
;; docs/strings.md

; ============================================================================
; The text after the subject
; ============================================================================

(assert (= (string/find "hello" @"ll") 2) "find takes an @string needle")
(assert (string/contains? "hello, needle" @"lo, needle")
        "contains? takes an @string needle")
(assert (string/starts-with? "hello" @"he")
        "starts-with? takes an @string prefix")
(assert (string/ends-with? "hello" @"lo") "ends-with? takes an @string suffix")
(assert (= (string/split "a,b" @",") ["a" "b"])
        "split takes an @string delimiter")
(assert (= (string/replace "hello" @"l" "L") "heLLo")
        "replace takes an @string to find")
(assert (= (string/replace "hello" "l" @"L") "heLLo")
        "replace takes an @string to put in")
(assert (= (string/join ["a" "b"] @"-") "a-b") "join takes an @string separator")
(assert (= (string/join [@"a" "b"] "-") "a-b") "join takes @string parts")
(assert (has? "hello, needle" @"lo, needle") "has? takes an @string substring")

; ============================================================================
; The subject
; ============================================================================

(assert (= (string/repeat @"ab" 2) "abab") "repeat takes an @string")
(assert (= (uri-encode @"a b") "a%20b") "uri-encode takes an @string")
(assert (= (string/format @"x{}" 1) "x1") "format takes an @string template")

; ============================================================================
; The value put writes
; ============================================================================

(assert (= (put "abc" 1 @"x") "axc") "put writes an @string into a string")
(def word @"abc")
(put word 1 @"x")
(assert (= (freeze word) "axc") "put writes an @string into an @string")
(def self @"x")
(put self 0 self)
(assert (= (freeze self) "x") "put may write an @string into itself")
