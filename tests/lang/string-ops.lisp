(elle/epoch 22)
; audited: 2026-12-05
;; What each string operation answers on a fixed input, and the error it emits for an argument it refuses.
;; docs/strings.md

(defn error-kind [f]
  (let [[ok? result] (protect (f))]
    (if ok? :no-error (get result :error))))

; ============================================================================
; Answers
; ============================================================================

(assert (= (length "hello") 5) "length counts the graphemes")
(assert (= (string/upcase "hello") "HELLO") "upcase")
(assert (= (string/downcase "HELLO") "hello") "downcase")

(assert (= (string/split "a,b,c" ",") ["a" "b" "c"]) "split on a comma")
(assert (= (string/split "hello" "ll") ["he" "o"])
        "split on a delimiter of two characters")
(assert (= (string/split "hello" "xyz") ["hello"])
        "split with no match answers the whole string")

(assert (= (string/replace "hello world" "world" "elle") "hello elle")
        "replace a word")
(assert (= (string/replace "aaa" "a" "bb") "bbbbbb")
        "replace every match, with a longer text")

(assert (string/contains? "hello world" "world") "contains a word")
(assert (not (string/contains? "hello" "xyz")) "does not contain")
(assert (string/starts-with? "hello" "hel") "starts with a prefix")
(assert (not (string/starts-with? "hello" "world")) "does not start with")
(assert (string/ends-with? "hello" "llo") "ends with a suffix")
(assert (not (string/ends-with? "hello" "world")) "does not end with")

(assert (= (string/join (list "a" "b" "c") ",") "a,b,c") "join three")
(assert (= (string/join (list "hello") " ") "hello")
        "join one adds no separator")
(assert (= (string/join (list) ",") "") "join none answers the empty string")

; ============================================================================
; Refusals
; ============================================================================

(assert (= (error-kind (fn [] (string/split 42 ","))) :type-error)
        "split refuses a number to split")
(assert (= (error-kind (fn [] (string/split "hello" 42))) :type-error)
        "split refuses a number as the delimiter")
(assert (= (error-kind (fn [] (string/split "hello" ""))) :argument-error)
        "split refuses an empty delimiter")

(assert (= (error-kind (fn [] (string/replace 42 "l" "x"))) :type-error)
        "replace refuses a number to search")
(assert (= (error-kind (fn [] (string/replace "hello" 42 "x"))) :type-error)
        "replace refuses a number to find")
(assert (= (error-kind (fn [] (string/replace "hello" "l" 42))) :type-error)
        "replace refuses a number to put in")
(assert (= (error-kind (fn [] (string/replace "hello" "" "x"))) :argument-error)
        "replace refuses an empty text to find")

(assert (= (error-kind (fn [] (string/trim 42))) :type-error)
        "trim refuses a number")

(assert (= (error-kind (fn [] (string/contains? 42 "l"))) :type-error)
        "contains refuses a number to search")
(assert (= (error-kind (fn [] (string/contains? "hello" 42))) :type-error)
        "contains refuses a number to find")
(assert (= (error-kind (fn [] (string/starts-with? 42 "h"))) :type-error)
        "starts-with refuses a number to test")
(assert (= (error-kind (fn [] (string/starts-with? "hello" 42))) :type-error)
        "starts-with refuses a number as the prefix")
(assert (= (error-kind (fn [] (string/ends-with? 42 "o"))) :type-error)
        "ends-with refuses a number to test")
(assert (= (error-kind (fn [] (string/ends-with? "hello" 42))) :type-error)
        "ends-with refuses a number as the suffix")

(assert (= (error-kind (fn [] (string/join (list) 42))) :type-error)
        "join refuses a number as the separator")
(assert (= (error-kind (fn [] (string/join (list "a" 42 "c") ","))) :type-error)
        "join refuses a number among the parts")
