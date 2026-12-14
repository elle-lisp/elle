(elle/epoch 22)
; audited: 2026-12-14
; An operation and a Has of leek read the copy of each operand that points to a region, at any depth, and stop at an operand that has no copy.
; src/leek/rules.md
;
; The counter-factuals: a leek that handed the host a pointer would answer
; false for the :eq of two leaves of equal text, would stop at their :lt, and
; would run past the :not of a closure and the :eq of a cell. A leek that
; copied one level would answer false for `equal-inside`. A leek that stopped
; at every pointer would stop at the :not of an array, and would stop with
; :no-rule at the sum of an array, where the intrinsic raises. A leek that made
; the copy inside the guard of the intrinsic would raise at the :not of a
; closure.

(def {:array-of array-of
      :cell-of cell-of
      :closure-of closure-of
      :const-of const-of
      :expect-raise expect-raise
      :expect-run expect-run
      :expect-stop expect-stop
      :function function
      :leek leek
      :make-block make-block
      :op-of op-of
      :refusal-of refusal-of
      :release release
      :ret ret
      :stop-of stop-of} ((import "./leek/helpers")))
(def {:compared-text text :equal-inside equal-inside :text-compare text-compare}
  ((import "./leek/plain")))
(def after "abd, a leaf of text")

(each [op other want] in [[:eq text true] [:eq after false] [:ne text false]
                          [:lt after true] [:ge after false]]
  (expect-run (leek [(text-compare op other)]) want []
              (string op " of the strings " text " and " other)))

(expect-run (leek [equal-inside]) true []
            "an :eq of two pairs reads the regions they hold")

(defn array-op [instr]
  "A function whose register 0 points to an empty mutable array and whose
   register 1 holds 1, and which returns what INSTR writes into the register 2."
  (function [(make-block 0 [(array-of 0 []) (const-of 1 1) instr (release 0)]
                         (ret 2))]))

(expect-run (leek [(array-op (op-of :compare 2 :eq 1 0))]) false []
            "an :eq of an immediate and an array")
(expect-run (leek [(array-op (op-of :unary-op 2 :not 0))]) false []
            "the :not of an array")

(each [instr what] in [[(op-of :bin-op 2 :add 0 1) "the sum of an array"]
                       [(op-of :convert 2 :int-to-float 0)
                        "the float of an array"]]
  (expect-raise [(array-op instr)] [nil 2] what))

; Function 0 answers 1.
(def inner (function [(make-block 0 [(const-of 0 1)] (ret 0))] :id 0))
(expect-stop (refusal-of (fn []
                           (leek [(function
                                    [(make-block 0
                                       [(closure-of 0 0 [])  ; 0
                                        (op-of :unary-op 1 :not 0)]  ; 1
                                       (ret 1))]) inner]))) :no-rule
             :unary-op [nil 1] nil "the :not of a closure")
(expect-stop (stop-of [(const-of 0 1)  ; 0
                       (cell-of 1 0)  ; 1
                       (op-of :compare 2 :eq 1 1)] 2)  ; 2
             :no-rule :compare [nil 2] nil "an :eq of a cell")

(println "leek-operands: ok")
