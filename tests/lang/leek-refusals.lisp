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
# wrote any ValueConst would write the string.

(include-file "leek/helpers.lisp")

(defn stop-of [instrs r]
  "The error leek raises on a function of INSTRS that returns the register R."
  (refusal-of (fn [] (leek [(function [(make-block 0 instrs (ret r))])]))))

(defn expect-stop [e reason kind at native what]
  "Assert that the error E is leek's, with REASON, KIND, AT and NATIVE."
  (assert (= [:leek reason kind at native]
             [e:error e:reason e:kind e:at e:native]) what))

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
             :call [nil 1] nil "a callee that is no native")

(expect-stop (stop-of [{:kind :value-const :dst 0 :value "abc"}] 0) :bad-operand
             :value-const [nil 0] nil "a ValueConst that holds no native")

(println "leek-refusals: ok")
