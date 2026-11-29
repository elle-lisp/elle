(elle/epoch 19)
# audited: 2026-11-29
# Leek runs each operation of a BinOp, a UnaryOp, a Convert and a Compare by the host's intrinsic, and reads identity by region.
# src/leek/rules.md
#
# The counter-factuals: a leek that ran one operation for every :op would
# answer 12 for the :sub of 7 and 5, and one that swapped its operands would
# answer -2. A leek whose Convert wrote its operand would answer the integer 3
# for :int-to-float, and 2.7 for :float-to-int. A leek with one table of
# operations for the four kinds would answer true for a BinOp of :eq. A leek
# that handed the host a pointer would answer false for the :not of an array,
# and would stop with :bad-operand at its :add. A leek whose Identical ran :eq
# would answer true for 7 and 7.0, one that compared two values would answer
# true for `twins`, and one that ran `%identical?` on two pointers would answer
# false for `same`. A leek whose Identical read no register, or one alone, would
# give fewer than two verdicts in `same-stale`. A leek whose CheckSignalBound
# checked the signal of a closure would stop at `k`, which declares none.

(include-file "leek/helpers.lisp")

(defn op-unit [kind op operands]
  "A unit that loads the immediates OPERANDS, and returns what KIND gives for
   OP over them."
  (def regs (->array (range (length operands))))
  (def loads (->array (map (fn [r] (const-of r (get operands r))) regs)))
  [(function [(make-block 0 (concat loads [(op-of kind 9 op ;regs)]) (ret 9))])])

(each [kind op operands want] in [[:bin-op :add [7 5] 12] [:bin-op :sub [7 5] 2]
                                  [:bin-op :mul [7 5] 35] [:bin-op :div [7 2] 3]
                                  [:bin-op :rem [7 2] 1]
                                  [:bin-op :bit-and [6 3] 2]
                                  [:bin-op :bit-or [6 3] 7]
                                  [:bin-op :bit-xor [6 3] 5]
                                  [:bin-op :shl [3 2] 12]
                                  [:bin-op :shr [12 2] 3]
                                  [:bin-op :add [1 2.5] 3.5]
                                  [:unary-op :neg [7] -7]
                                  [:unary-op :not [nil] true]
                                  [:unary-op :not [7] false]
                                  [:unary-op :bit-not [5] -6]
                                  [:convert :float-to-int [2.7] 2]
                                  [:compare :eq [7 7] true]
                                  [:compare :eq [7 5] false]
                                  [:compare :eq [:a :a] true]
                                  [:compare :ne [7 5] true]
                                  [:compare :ne [7 7] false]
                                  [:compare :lt [5 7] true]
                                  [:compare :lt [7 7] false]
                                  [:compare :le [7 7] true]
                                  [:compare :le [7 5] false]
                                  [:compare :gt [7 5] true]
                                  [:compare :gt [7 7] false]
                                  [:compare :ge [7 7] true]
                                  [:compare :ge [5 7] false]]
  (expect-run (leek (op-unit kind op operands)) want []
              (string kind " " op " of " operands)))

# 3 equals 3.0, so the type tells the two apart.
(def floated (get (leek (op-unit :convert :int-to-float [3])) :result))
(assert (= [:float 3.0] [(type-of floated) floated])
        ":int-to-float answers a float")

(defn op-stop [kind op operands]
  "The error leek raises for KIND with OP over the immediates OPERANDS."
  (refusal-of (fn [] (leek (op-unit kind op operands)))))

(expect-stop (op-stop :bin-op :div [7 0]) :bad-operand :bin-op [nil 2] nil
             "a division by zero")
(expect-stop (op-stop :bin-op :add [:a 1]) :bad-operand :bin-op [nil 2] nil
             "an operand the operation refuses")
(expect-stop (op-stop :bin-op :eq [7 7]) :bad-operand :bin-op [nil 2] nil
             "a BinOp of a Compare's :op")
(expect-stop (op-stop :compare :add [7 7]) :bad-operand :compare [nil 2] nil
             "a Compare of a BinOp's :op")
(expect-stop (op-stop :unary-op :int-to-float [7]) :bad-operand
             :unary-op [nil 1] nil "a UnaryOp of a Convert's :op")
(expect-stop (op-stop :convert :neg [7]) :bad-operand :convert [nil 1] nil
             "a Convert of a UnaryOp's :op")

(defn pointer-stop [instr]
  "The error leek raises at INSTR, whose register 0 points to an array and
   whose register 1 holds 1."
  (stop-of [(array-of 0 []) (const-of 1 1) instr] 2))

(expect-stop (pointer-stop (op-of :bin-op 2 :add 0 1)) :no-rule :bin-op [nil 2]
             nil "a BinOp of a pointer")
(expect-stop (pointer-stop (op-of :compare 2 :eq 1 0)) :no-rule :compare [nil 2]
             nil "a Compare with a pointer")
(expect-stop (pointer-stop (op-of :unary-op 2 :not 0)) :no-rule
             :unary-op [nil 2] nil "a UnaryOp of a pointer")
(expect-stop (pointer-stop (op-of :convert 2 :int-to-float 0)) :no-rule
             :convert [nil 2] nil "a Convert of a pointer")

(defn same-unit [a b]
  "A unit that returns whether the immediates A and B are identical."
  [(function [(make-block 0 [(const-of 0 a) (const-of 1 b) (identical-of 2 0 1)]
                          (ret 2))])])

(expect-run (leek (same-unit 7 7)) true [] "an integer is identical to itself")
(expect-run (leek (same-unit 7 7.0)) false []
            "an integer and a float are two immediates")
(expect-run (leek (same-unit nil ())) false []
            "nil and the empty list are two immediates")
(expect-run (leek [same]) true [] "two registers that point to one region")
(expect-run (leek [twins]) false [] "two regions that hold equal values")

(def apart
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (const-of 1 nil)  # 1
                          (identical-of 2 0 1)  # 2
                          (release 0)]  # 3
                         (ret 2))]))  # 4
(expect-run (leek [apart]) false [] "a pointer and an immediate")

(def same-stale
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (array-of 1 [])  # 1  y, region 1
                          (release 1)  # 2
                          (release 0)  # 3
                          (identical-of 2 0 1)]  # 4  reads x, then y
                         (ret 2))]))  # 5
(expect-run (leek [same-stale]) false
            [{:verdict :stale :at [nil 4] :reg 0 :region 0 :freed [nil 3]}
             {:verdict :stale :at [nil 4] :reg 1 :region 1 :freed [nil 2]}]
            "an Identical uses its :lhs, then its :rhs")

(expect-run (leek [bounded]) nil [] "a CheckSignalBound of an array runs on")

(def k (function [(make-block 0 [(const-of 0 nil)] (ret 0))] :id 0))
(def bound-closure
  (function [(make-block 0
                         [(closure-of 0 0 [])  # 0  k, region 0
                          (bound-of 0)  # 1
                          (release 0)  # 2
                          (const-of 1 7)]  # 3
                         (ret 1))]))  # 4
(expect-run (leek [bound-closure k]) 7 []
            "a CheckSignalBound of a closure checks nothing")

(println "leek-plain: ok")
