(elle/epoch 19)
# audited: 2026-11-29
# Leek stops with an error, naming the native, at a call it cannot run, and at a ValueConst that holds no native.
# src/leek/overview.md
#
# The counter-factuals: a leek that called `first` or `fiber/resume` here
# would stop with :bad-operand, because neither takes no argument. A leek
# that kept the first pair of `(list 1 1)` alone would hold a pair whose tail
# is no pointer and no immediate. A leek that copied every array as a mutable
# one would let `%push-array-mut` grow the result of `array`. A leek that
# wrote any ValueConst would write the string. A leek that ran `array` on a
# closure would answer a pointer, not stop.

(include-file "leek/helpers.lisp")

(defn stop-of [instrs r]
  "The error leek raises on a function of INSTRS that returns the register R."
  (refusal-of (fn [] (leek [(function [(make-block 0 instrs (ret r))])]))))

(expect-stop (stop-of [(native-of 0 "first") (call-of 1 0 [])] 1) :no-spec
             :call [nil 1] "first" "a native that declares no :spec")

(expect-stop (stop-of [(native-of 0 "fiber/resume") (call-of 1 0 [])] 1)
             :no-rule :call [nil 1] "fiber/resume"
             "a native that resumes a fiber")

(expect-stop (stop-of [(const-of 0 1) (native-of 1 "list") (call-of 2 1 [0 0])]
                      2) :no-rule :call [nil 2] "list"
             "a native that makes two heap values")

(expect-stop (stop-of [(native-of 0 "array")  # 0
                       (call-of 1 0 [])  # 1  an immutable array
                       (const-of 2 1)  # 2
                       (native-of 3 "%push-array-mut")  # 3
                       (call-of 4 3 [1 2])] 4)  # 4
             :bad-operand :call [nil 4] "%push-array-mut"
             "a native that raises an error")

(expect-stop (stop-of [(const-of 0 1) (call-of 1 0 [])] 1) :no-rule
             :call [nil 1] nil "a callee that is no closure and no native")

(expect-stop (refusal-of (fn []
                           (leek [(function
                                    [(make-block 0
                                       [(closure-of 0 0 [])  # 0
                                        (native-of 1 "array")  # 1
                                        (call-of 2 1 [0])]  # 2
                                       (ret 2))])
                                  (function
                                    [(make-block 0 [(const-of 0 1)] (ret 0))]
                                    :id 0)]))) :no-rule :call [nil 2] "array"
             "a native handed a closure")

(expect-stop (stop-of [{:kind :value-const :dst 0 :value "abc"}] 0) :bad-operand
             :value-const [nil 0] nil "a ValueConst that holds no native")

(println "leek-refusals: ok")
