(elle/epoch 22)
; audited: 2026-12-14
; A release an arm of a binding's branch init runs frees nothing that a later form or the tail callee reads.
; docs/impl/region/bound.md
;
; The soundness face of region-tail-operand-bound.lisp. An arm of the init
; releases what only a sibling arm hands the call. Each witness below gets its
; parameter fresh from a driver's tail call, so the frame holds the only
; reference, and then reads it after the arm has run. Under
; `--trace=guardfree` a freed page faults at the read. Every string a driver
; hands over runs over 8 bytes, because a shorter one lives in its value and
; has no page to free (docs/impl/inline.md).
;
; (u1) the array arm: the callee reads every grapheme of the array.
; (u2) the parameter arm: the call moves the parameter, and the callee reads it.
; (u3) a `def` after the binder reads the parameter by its own name.
; (u4) a later operand reads the parameter by its own name.
; (u5) a closure built after the binder captures the parameter, and the callee
;      calls it.
; (u6) an arm borrows its value out of the parameter with an inline `%first`.
;      That arm names the parameter's region, so it runs no release.
; (u7) a native callee: its fall-through runs the release behind the call,
;      which must find the slot the arm stamped.
; (u8) two tail calls in the arms of a later branch read the name.
; (u9) a `break` between the binder and the call, on the path that reads the
;      parameter and on the path that does not.

(defn walk-back [gs]
  "The count of gs's items left once its trailing spaces are dropped."
  (var i (length gs))
  (while (and (> i 0) (= (gs (dec i)) " ")) (assign i (dec i)))
  i)

(defn walk-from [gs from n]
  "The count of gs's items from `from` up to `n`, read one by one."
  (var i from)
  (while (< i n)
    (gs i)
    (assign i (inc i)))
  (- i from))

(defn call-with [gs f]
  "The length of gs plus what f answers, after a loop no graft replaces."
  (var i 0)
  (while (< i 1) (assign i (inc i)))
  (+ (length gs) (f)))

(defn walk-str [x]
  "The length of x, after a loop no graft replaces."
  (var i 0)
  (while (< i 1) (assign i (inc i)))
  (length x))

(defn by-def [s]
  (def gs (if (string? s) (->array s) s))
  (walk-back gs))

(defn later-def [s]
  (def gs (if (string? s) (->array s) s))
  (def n (length s))
  (walk-from gs 0 n))

(defn later-operand [s]
  (def gs (if (string? s) (->array s) s))
  (walk-from gs 0 (length s)))

(defn later-closure [s]
  (def gs (if (string? s) (->array s) s))
  (call-with gs (fn [] (length s))))

(defn head-of [s]
  (def h (if (%pair? s) (%first s) s))
  (walk-str h))

(defn native-def [s]
  (def gs (if (string? s) (->array s) s))
  (length gs))

(defn two-calls [s c]
  (def gs (if (string? s) (->array s) s))
  (if c (walk-back gs) (walk-from gs 0 (length gs))))

(defn broken [s c]
  (block :b
    (def gs (if (string? s) (->array s) s))
    (when c (break :b (length s)))
    (walk-back gs)))

(defn broken-blind [s c]
  (block :b
    (def gs (if (string? s) (->array s) s))
    (when c (break :b 0))
    (walk-back gs)))

(defn text []
  (string "abcdefgh " 1 "  "))
(defn items []
  (array "a" (string "item-value-" 1) " "))
(defn heads []
  (list (string "head-first-" 1) (string "head-second-" 2)))

(defn drive [f]
  (f (text)))
(defn drive-items [f]
  (f (items)))
(defn drive-heads [f]
  (f (heads)))
(defn drive-2 [f c]
  (f (text) c))

(var k 0)
(while (%lt k 300)
  (assert (= (drive by-def) 10) "u1: the callee reads the array whole")
  (assert (= (drive-items by-def) 2) "u2: the moved parameter is read whole")
  (assert (= (drive later-def) 12) "u3: a later def reads the parameter")
  (assert (= (drive later-operand) 12) "u4: a later operand reads the parameter")
  (assert (= (drive later-closure) 24) "u5: the closure reads the parameter")
  (assert (= (drive-heads head-of) 12) "u6: the borrowed element is read whole")
  (assert (= (drive head-of) 12) "u6: the parameter arm moves the string")
  (assert (= (drive native-def) 12) "u7: the native callee reads the array")
  (assert (= (drive-items native-def) 3) "u7: the native callee reads the items")
  (assert (= (drive-2 two-calls true) 10) "u8: the first callee reads the array")
  (assert (= (drive-2 two-calls false) 12) "u8: the second callee reads it")
  (assert (= (drive-2 broken true) 12) "u9: the break reads the parameter")
  (assert (= (drive-2 broken false) 10) "u9: the call reads the array")
  (assert (= (drive-2 broken-blind true) 0) "u9: the break reads nothing")
  (assert (= (drive-2 broken-blind false) 10) "u9: the call reads the array")
  (assign k (%add k 1)))

(println "region-tail-operand-bound-uaf: ok")
