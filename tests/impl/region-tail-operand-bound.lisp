(elle/epoch 22)
; audited: 2026-12-14
; A binding's branch init hands a tail call one arm's value, so the other arm releases what only it names.
; docs/impl/region/bound.md
;
; Each subject binds a name to a branch over its parameter `s`. On a string, one
; arm hands the name a fresh array of the graphemes. On an array, the other arm
; hands the name `s` itself. A tail call then reads the name whole. On the
; string path the callee receives the array, and the frame still owes its
; release of `s`, so the string arm runs it once the array is built.
;
; The subjects bind the branch by a `def`, by a `let`, and by a `def` beside a
; later operand that reads the name again, as a text helper's trim does. One
; more binds a `cond`. Each callee walks its operand with a loop, so no graft
; replaces the call and the tail call replaces the frame.
;
; The control takes the array arm on every call, where the release behind the
; call is the ownership move.
;
; The counter-factual: the call read the name as naming `s` on every path, and
; left the release of `s` behind the `TailCall`, where a closure callee never
; arrives. Each call through the string arm stranded the string. Every measured
; string runs over 8 bytes, because a shorter one lives in its value and has no
; region to strand (docs/impl/inline.md).
;
; This file is the LEAK gauge, an `arena/count` delta over a fixed window. The
; soundness complement is region-tail-operand-bound-uaf.lisp.

(def window 500)

(include-file "gauge/window.lisp")

(defn walk-back [gs]
  "The count of gs's items left once its trailing spaces are dropped."
  (var i (length gs))
  (while (and (> i 0) (= (gs (dec i)) " ")) (assign i (dec i)))
  i)

(defn walk-from [gs from n]
  "The count of gs's items from `from` up to `n`."
  (var i from)
  (while (< i n) (assign i (inc i)))
  (- i from))

; (a) a `def` bound to the branch.
(defn by-def [s]
  (def gs (if (string? s) (->array s) s))
  (walk-back gs))

; (b) a `let` bound to the branch.
(defn by-let [s]
  (let [gs (if (string? s) (->array s) s)]
    (walk-back gs)))

; (c) a later operand reads the name again.
(defn by-def-later [s]
  (def gs (if (string? s) (->array s) s))
  (walk-from gs 0 (length gs)))

; (d) a `cond` bound to the name.
(defn by-cond [s]
  (def gs
    (cond
      (string? s) (->array s)
      true s))
  (walk-back gs))

(def text-d (measure (fn () (by-def (string "abcdefgh " 1 "  "))) 20 window))
(def let-d (measure (fn () (by-let (string "abcdefgh " 1 "  "))) 20 window))
(def later-d
  (measure (fn () (by-def-later (string "abcdefgh " 1 "  "))) 20 window))
(def cond-d (measure (fn () (by-cond (string "abcdefgh " 1 "  "))) 20 window))
(def pass-d
  (measure (fn () (by-def (array "a" (string "item-value-" 1) " "))) 20 window))

(println "region-tail-operand-bound deltas over " window " iters:")
(println "  def, the string arm      " text-d)
(println "  let, the string arm      " let-d)
(println "  def and a later operand  " later-d)
(println "  cond, the string arm     " cond-d)
(println "  control: the array arm   " pass-d)

; Each strand is at least one object per call, so a surviving one reads at
; least the window. 100 is slack for the one-time intercept.
(def bounded? (bounded-by 100))

(bounded? text-d "the string a def-bound branch's array arm displaces")
(bounded? let-d "the string a let-bound branch's array arm displaces")
(bounded? later-d "the string beside a later operand that reads the name")
(bounded? cond-d "the string a cond-bound branch's array arm displaces")
(bounded? pass-d "control: the array the call receives itself")

; Value preservation, and the call sites that keep the type of `s` unknown, so
; the branch survives the fold.
(assert (= (by-def "ab  ") 2) "by-def on a string")
(assert (= (by-def ["a" " "]) 1) "by-def on an array")
(assert (= (by-let "ab  ") 2) "by-let on a string")
(assert (= (by-let ["a" " "]) 1) "by-let on an array")
(assert (= (by-def-later "abc") 3) "by-def-later on a string")
(assert (= (by-def-later ["a" "b"]) 2) "by-def-later on an array")
(assert (= (by-cond "a ") 1) "by-cond on a string")
(assert (= (by-cond ["a" "b" " "]) 2) "by-cond on an array")

(println "region-tail-operand-bound: ok")
