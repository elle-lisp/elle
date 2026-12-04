(elle/epoch 22)
; audited: 2026-12-02
; Leek stops with an error, naming the native, at a call it cannot run, and raises where a native raises.
; src/leek/overview.md
;
; The counter-factuals: a leek that called `first` here would raise, because
; `first` refuses a call of no argument. A leek that kept the first pair of
; `(list 1 1)` alone would hold a pair whose tail is no pointer and no
; immediate. A leek that copied every array as a mutable
; one would let `%push-array-mut` grow the result of `array`. A leek that ran
; `array` on a closure would answer a pointer, not stop. A leek that stopped
; where `%push-array-mut` raises would answer no :signal.

(def {:call-of call-of
      :closure-of closure-of
      :const-of const-of
      :expect-raise expect-raise
      :expect-stop expect-stop
      :function function
      :leek leek
      :make-block make-block
      :native-of native-of
      :refusal-of refusal-of
      :ret ret
      :returning returning
      :stop-of stop-of} ((import "./leek/helpers")))

(expect-stop (stop-of [(native-of 0 "first") (call-of 1 0 [])] 1) :no-spec
             :call [nil 1] "first" "a native that declares no :spec")

(expect-stop (stop-of [(const-of 0 1) (native-of 1 "list") (call-of 2 1 [0 0])]
                      2) :no-rule :call [nil 2] "list"
             "a native that makes two heap values")

(expect-raise (returning [(native-of 0 "array")  ; 0
                          (call-of 1 0 [])  ; 1  an immutable array, region 0
                          (const-of 2 1)  ; 2
                          (native-of 3 "%push-array-mut")  ; 3
                          (call-of 4 3 [1 2])]  ; 4
                         4) [nil 4] "a native that raises an error")

(expect-stop (stop-of [(const-of 0 1) (call-of 1 0 [])] 1) :no-rule
             :call [nil 1] nil "a callee that is no closure and no native")

(expect-stop (refusal-of (fn []
                           (leek [(function
                                    [(make-block 0
                                       [(closure-of 0 0 [])  ; 0
                                        (native-of 1 "array")  ; 1
                                        (call-of 2 1 [0])]  ; 2
                                       (ret 2))])
                                  (function
                                    [(make-block 0 [(const-of 0 1)] (ret 0))]
                                    :id 0)]))) :no-rule :call [nil 2] "array"
             "a native handed a closure")

(println "leek-refusals: ok")
