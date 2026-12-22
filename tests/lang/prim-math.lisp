(elle/epoch 22)
; audited: 2026-12-20
; abs, sqrt, log, pow, trig, floor, ceil, round, their math/ names, the constants
; and the f64 bit patterns answer as documented.
; docs/stdlib.md

(assert (= (sqrt 16) 4.0) "sqrt int")
(assert (= (sqrt 16.0) 4.0) "sqrt float")

(let [[ok? _] (protect ((fn [] (sqrt "hello"))))]
  (assert (not ok?) "sqrt type error"))

; log
(assert (< (abs (- (log (math/e)) 1.0)) 1e-10) "log(e) = 1")
(assert (< (abs (- (log 8 2) 3.0)) 1e-10) "log base 2 of 8 = 3")

; pow
(assert (= (pow 2 8) 256) "pow int positive")
(assert (= (pow 2 -1) 0.5) "pow int negative exponent")
(assert (< (abs (- (pow 4.0 0.5) 2.0)) 1e-10) "pow float")

; trig
(assert (= (sin 0) 0.0) "sin(0) = 0")
(assert (= (cos 0) 1.0) "cos(0) = 1")

; abs
(assert (= (abs 5) 5) "abs pos int")
(assert (= (abs -5) 5) "abs neg int")
(assert (= (abs 0) 0) "abs zero")
(assert (= (abs 3.5) 3.5) "abs pos float")
(assert (= (abs -3.5) 3.5) "abs neg float")
(assert (= (abs 0.0) 0.0) "abs zero float")
(def [ok _] (protect (abs "x")))
(assert (not ok) "abs rejects string")
; The absolute value of the smallest integer has no integer to wrap to.
(def [ok _] (protect (abs -9223372036854775808)))
(assert (not ok) "abs i64::MIN overflows")

; floor
(assert (= (floor 3) 3) "floor int passthrough")
(assert (= (floor -3) -3) "floor neg int passthrough")
(assert (= (floor 3.0) 3) "floor exact float")
(assert (= (floor 3.7) 3) "floor pos float")
(assert (= (floor 3.2) 3) "floor pos float low")
(assert (= (floor -3.2) -4) "floor neg float")
(assert (= (floor -3.7) -4) "floor neg float high")
(assert (= (floor -3.0) -3) "floor neg exact float")
(assert (= (floor 0.5) 0) "floor 0.5")
(assert (= (floor -0.5) -1) "floor -0.5")
(def [ok _] (protect (floor "x")))
(assert (not ok) "floor rejects string")

; ceil
(assert (= (ceil 3) 3) "ceil int passthrough")
(assert (= (ceil -3) -3) "ceil neg int passthrough")
(assert (= (ceil 3.0) 3) "ceil exact float")
(assert (= (ceil 3.2) 4) "ceil pos float")
(assert (= (ceil 3.7) 4) "ceil pos float high")
(assert (= (ceil -3.2) -3) "ceil neg float")
(assert (= (ceil -3.7) -3) "ceil neg float high")
(assert (= (ceil -3.0) -3) "ceil neg exact float")
(assert (= (ceil 0.5) 1) "ceil 0.5")
(assert (= (ceil -0.5) 0) "ceil -0.5")
(def [ok _] (protect (ceil "x")))
(assert (not ok) "ceil rejects string")

; round
(assert (= (round 3) 3) "round int passthrough")
(assert (= (round 3.4) 3) "round down")
(assert (= (round 3.5) 4) "round half up")
(assert (= (round 3.6) 4) "round up")
(assert (= (round -3.4) -3) "round neg down")
(assert (= (round -3.5) -4) "round neg half away")
(assert (= (round -3.6) -4) "round neg up")
(assert (= (round 0.5) 1) "round 0.5")
(assert (= (round -0.5) -1) "round -0.5")
(def [ok _] (protect (round "x")))
(assert (not ok) "round rejects string")

; rounding under its math/ names
(assert (= math/floor floor) "math/floor is floor")
(assert (= math/ceil ceil) "math/ceil is ceil")
(assert (= math/round round) "math/round is round")
(assert (= (math/floor 3.7) 3) "math/floor 3.7")
(assert (= (math/floor -3.2) -4) "math/floor -3.2")
(assert (= (math/ceil 3.2) 4) "math/ceil 3.2")
(assert (= (math/round 2.5) 3) "math/round 2.5")
(assert (= (math/round -2.5) -3) "math/round -2.5 goes away from zero")
(assert (integer? (math/round 2.5)) "math/round gives an integer")
(assert (= (math/floor 7) 7) "math/floor passes an integer through")
(assert (= (doc math/round) (doc round)) "math/round shows round's docstring")

(let [[ok? _] (protect ((fn [] (math/round "hello"))))]
  (assert (not ok?) "math/round type error"))

; constants
(assert (float? (math/pi)) "pi is float")
(assert (float? (math/e)) "e is float")
(assert (= (math/inf) (/ 1.0 0.0)) "inf")

; IEEE 754 f64 bit patterns
(assert (= (math/f64-bits 1.0) 0x3ff0000000000000) "f64-bits of 1.0")
(assert (= (math/f64-bits 1) (math/f64-bits 1.0))
        "f64-bits takes an integer as the float it equals")
(assert (= (math/f64-bits 0.0) 0) "f64-bits of 0.0 is no bit")
(assert (= (math/f64-bits -0.0) (bit/shl 1 63))
        "f64-bits of -0.0 is the sign bit alone, a negative integer")
(assert (= (math/f64-from-bits 0x3ff8000000000000) 1.5) "f64-from-bits of 1.5")
(assert (= (math/f64-from-bits 0x7ff0000000000000) (math/inf))
        "f64-from-bits of inf")
(assert (nan? (math/f64-from-bits 0x7ff8000000000000)) "f64-from-bits of a NaN")
(let [least (math/f64-from-bits 1)]
  (assert (> least 0.0) "one bit is the least subnormal, above 0")
  (assert (= 0.0 (/ least 2)) "and half of it rounds to 0"))

; The counter-factual: a conversion through f32, or one that answers one NaN
; for every NaN, passes each assertion above.
(each bits in [0 1 -1 0x7ff8000000000abc 0x7ff0000000000001 (bit/shl 1 63)
               0x7fefffffffffffff 0x3ff0000000000001]
  (assert (= bits (math/f64-bits (math/f64-from-bits bits)))
          (string "a bit pattern comes back from its float: " bits)))
(each x in [0.1 -2.5 1e300 (math/inf) (math/-inf)]
  (assert (= x (math/f64-from-bits (math/f64-bits x)))
          (string "a float comes back from its bit pattern: " x)))

(let [[ok? err] (protect ((fn [] (math/f64-bits "hello"))))]
  (assert (and (not ok?) (= :type-error (err :error))) "f64-bits type error"))
(let [[ok? err] (protect ((fn [] (math/f64-from-bits 1.5))))]
  (assert (and (not ok?) (= :type-error (err :error)))
          "f64-from-bits takes an integer alone"))

(println "prim-math: all tests passed")
