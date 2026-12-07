(elle/epoch 22)
; audited: 2026-12-06
; Mixed integer and float arithmetic, IEEE 754 values, integer overflow, hashing, parity, and min and max.
; docs/types.md
; docs/intrinsics.md

; ── Mixed int/float arithmetic ──────────────────────────────────────────
(assert (= (+ 1 0.5) 1.5) "+ int float")
(assert (= (- 1 0.5) 0.5) "- int float")
(assert (= (* 2 0.5) 1.0) "* int float")
(assert (= (/ 1.0 2) 0.5) "/ float int")
(assert (= (/ 7.0 2) 3.5) "/ float int non-even")

; ── Integer division truncates ──────────────────────────────────────────
(assert (= (/ 5 3) 1) "int div truncates")
(assert (= (/ -5 3) -1) "int div truncates negative")

; ── Float display preserves type ────────────────────────────────────────
(assert (= (string 3.0) "3.0") "float string keeps .0")
(assert (= (string 3.14) "3.14") "float string keeps decimals")
(assert (= (string 0.0) "0.0") "zero float string")

; ── IEEE 754 division ──────────────────────────────────────────────────
(assert (inf? (/ 1.0 0.0)) "float/0 = inf")
(assert (inf? (/ 1.0 0)) "float/int0 = inf")
(assert (inf? (/ -1.0 0.0)) "-float/0 = -inf")
(assert (nan? (/ 0.0 0.0)) "0.0/0.0 = NaN")
(def [ok _] (protect (/ 1 0)))
(assert (not ok) "int/0 errors")

; ── IEEE 754 constants ──────────────────────────────────────────────────
(assert (inf? (+inf)) "+inf is infinite")
(assert (inf? (-inf)) "-inf is infinite")
(assert (nan? (nan)) "nan is NaN")
(assert (= (string (+inf)) "inf") "+inf displays as inf")
(assert (= (string (-inf)) "-inf") "-inf displays as -inf")
(assert (= (string (nan)) "NaN") "nan displays as NaN")

; ── Hash consistency ────────────────────────────────────────────────────
(assert (= (hash 1) (hash 1.0)) "hash 1 = hash 1.0")
(assert (= (hash 0) (hash 0.0)) "hash 0 = hash 0.0")
(assert (= (hash -1) (hash -1.0)) "hash -1 = hash -1.0")

; ── Sort mixed ──────────────────────────────────────────────────────────
(assert (= (sort [2 0.5 1 1.5]) [0.5 1 1.5 2]) "sort mixed")

; ── pow mixed ───────────────────────────────────────────────────────────
(assert (= (pow 2 -1) 0.5) "pow int neg exp")
(assert (= (pow 2.0 -1) 0.5) "pow float neg exp")
(assert (= (pow 2.0 3) 8.0) "pow float int")
(assert (= (pow 0 0) 1) "pow 0 0")

; ── Integer overflow ───────────────────────────────────────────────────
; Integers are 64-bit two's-complement and wrap on overflow, on every tier.
(assert (= (+ 9223372036854775807 1) -9223372036854775808)
        "int add overflow wraps")
(assert (= (- -9223372036854775808 1) 9223372036854775807)
        "int sub overflow wraps")
(assert (= (* 9223372036854775807 2) -2) "int mul overflow wraps")

; ── NaN comparisons ─────────────────────────────────────────────────────
; An ordering comparison with a NaN on either side is false.
(assert (not (< (nan) 1)) "NaN not < 1")
(assert (not (< 1 (nan))) "1 not < NaN")
(assert (not (> (nan) 1)) "NaN not > 1")

; ── even? / odd? ──────────────────────────────────────────────────────
(assert (even? 0) "even? 0")
(assert (even? 2) "even? 2")
(assert (even? -4) "even? -4")
(assert (not (even? 1)) "even? 1")
(assert (not (even? -3)) "even? -3")
(assert (odd? 1) "odd? 1")
(assert (odd? -3) "odd? -3")
(assert (not (odd? 0)) "odd? 0")
(assert (not (odd? 2)) "odd? 2")
(def [ok _] (protect (even? 1.5)))
(assert (not ok) "even? rejects float")
(def [ok _] (protect (even? "x")))
(assert (not ok) "even? rejects string")

; ── min / max ─────────────────────────────────────────────────────────
(assert (= (min 3) 3) "min single")
(assert (= (min 3 1 4 1 5) 1) "min variadic")
(assert (= (min -5 -3 -1) -5) "min negative")
(assert (= (min 3 2.5) 2.5) "min int float")
(assert (= (min 0.5 1 2) 0.5) "min variadic mixed")
(assert (= (max 3) 3) "max single")
(assert (= (max 3 1 4 1 5) 5) "max variadic")
(assert (= (max -5 -3 -1) -1) "max negative")
(assert (= (max 3 2.5) 3) "max int float")
(assert (= (max 0.5 1 2) 2) "max variadic mixed")
(def [ok _] (protect (min "a" 1)))
(assert (not ok) "min rejects non-number")
(def [ok _] (protect (max 1 "a")))
(assert (not ok) "max rejects non-number")
