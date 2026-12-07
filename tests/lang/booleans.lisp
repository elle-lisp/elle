(elle/epoch 22)
; audited: 2026-12-06
; true and false read, print, match and branch as themselves, and xor counts the truthy values.
; docs/types.md

; Boolean literals
(assert (= true true) "true literal")
(assert (= false false) "false literal")

; Truthiness in conditionals
(assert (= (if true 1 2) 1) "if true => then branch")
(assert (= (if false 1 2) 2) "if false => else branch")

; Boolean predicate
(assert (boolean? true) "boolean? on true")
(assert (boolean? false) "boolean? on false")

; Match on boolean values
(def @match-false
  (match false
    true "yes"
    false "no"))
(assert (= match-false "no") "match false")
(def @match-true
  (match true
    true "yes"
    false "no"))
(assert (= match-true "yes") "match true")

; Quoted booleans
(assert (= 'true true) "quoted true is boolean")

; Read roundtrip
(assert (= (read "true") true) "read true")

; String conversion
(assert (= (string true) "true") "string of true")

; Display roundtrip
(assert (= (read (string true)) true) "read(string(true)) roundtrip")

; xor is true when an odd number of its arguments are truthy
(assert (xor true) "xor single true")
(assert (not (xor false)) "xor single false")
(assert (xor true false) "xor true false")
(assert (not (xor true true)) "xor true true")
(assert (not (xor false false)) "xor false false")
(assert (not (xor true false true false)) "xor even truthy 4-arg")
(assert (xor true true true false) "xor odd truthy 4-arg")
(assert (not (xor)) "xor empty")
