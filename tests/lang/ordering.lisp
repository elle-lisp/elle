(elle/epoch 22)
; audited: 2026-12-06
; = and not= compare structure, an @string and an array equal their twins, and a NaN equals nothing.
; docs/types.md

; ============================================================================
; Structural equality
; ============================================================================

; Lists
(assert (= (list 1 2 3) (list 1 2 3)) "list structural eq")
(assert (not (= (list 1 2 3) (list 1 2 4))) "list structural neq")
(assert (= (list) (list)) "empty list eq")

; Arrays
(assert (= [1 2 3] [1 2 3]) "array structural eq")
(assert (not (= [1 2 3] [1 2 4])) "array structural neq")
(assert (= [] []) "empty array eq")

; Strings
(assert (= "hello" "hello") "string eq")
(assert (not (= "hello" "world")) "string neq")
(assert (= "" "") "empty string eq")

; Structs
(assert (= {:a 1 :b 2} {:a 1 :b 2}) "struct eq")
(assert (not (= {:a 1} {:a 2})) "struct neq")

; ============================================================================
; @string equality
; ============================================================================

(assert (= @"hello" @"hello") "@string structural eq")
(assert (not (= @"hello" @"world")) "@string structural neq")
(assert (= @"" @"") "empty @string eq")

; ============================================================================
; Cross-type inequality
; ============================================================================

(assert (not (= 1 "1")) "int != string")
(assert (not (= nil false)) "nil != false")
(assert (not (= nil ())) "nil != empty list")
(assert (= [1 2] @[1 2]) "array = @array (cross-mutability equality)")

; ============================================================================
; not=
; ============================================================================

(assert (not= 1 2) "not= different ints")
(assert (not (not= 1 1)) "not= equal ints")
(assert (not (not= 1 1.0)) "not= int float coercion")
(assert (not= "a" "b") "not= different strings")
(assert (not (not= "a" "a")) "not= equal strings")

; ============================================================================
; NaN equality — IEEE 754: NaN is unequal to everything, including itself.
; ============================================================================

(assert (not (= (sqrt -1) (sqrt -1))) "NaN ≠ NaN (IEEE 754)")
(assert (identical? (sqrt -1) (sqrt -1)) "NaN identical? NaN (bitwise)")
