(elle/epoch 22)
; audited: 2026-12-02
; The clean units of leek's tests that hold a kind which runs as a Call, or an ArraySliceFrom: leek gives each of them no verdict.
; src/leek/plant.md
; tests/lang/overview.md

(fn []
  (def {:array-of array-of
        :call-of call-of
        :capture-of capture-of
        :closure-of closure-of
        :const-of const-of
        :function function
        :kind-of kind-of
        :length-of length-of
        :make-block make-block
        :move-of move-of
        :native-of native-of
        :push-of push-of
        :ref-of ref-of
        :release release
        :ret ret
        :suspending-call-of suspending-call-of
        :template-of template-of} ((import "./helpers")))

  ; f is a frozen copy of m, and borrows x from it.
  (def freeze-twin
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  x, region 0
                            (array-of 1 [0])  ; 1  m, region 1
                            (move-of 0 :into 1)  ; 2  m owns x
                            (kind-of :freeze 2 1)  ; 3  f, region 2, points to x
                            (length-of 3 2)  ; 4
                            (release 2)  ; 5
                            (release 1)]  ; 6
                           (ret 3))]))  ; 7

  ; The push answers m itself, which holds 7 after it.
  (def pushes
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  m, region 0
                            (const-of 1 7)  ; 1
                            (push-of 2 0 1)  ; 2  answers m
                            (length-of 3 2)  ; 3
                            (release 0)]  ; 4
                           (ret 3))]))  ; 5

  ; Closure 0 answers its capture.
  (def gives
    (function [(make-block 0 [(capture-of 0 0)] (ret 0))] :id 0 :captures ['c]))

  ; The release of k stands after the call, so the caller's frame has to run on.
  (def suspends
    (function [(make-block 0
                           [(const-of 0 4)  ; 0
                            (closure-of 1 0 [0])  ; 1  k, region 0
                            (suspending-call-of 2 1 [])  ; 2
                            (release 1)]  ; 3
                           (ret 2))]))  ; 4

  (def suspends-native
    (function [(make-block 0
                           [(native-of 0 "array")  ; 0
                            (suspending-call-of 1 0 [])  ; 1  a, region 0
                            (length-of 2 1)  ; 2
                            (release 1)]  ; 3
                           (ret 2))]))  ; 4

  ; b holds the elements of a from 1 on.
  (def sliced
    (function [(make-block 0
                           [(template-of 0 [1 2 3])  ; 0  a, region 0
                            (ref-of :array-slice-from 1 0 1)  ; 1  b, region 1
                            (length-of 2 1)  ; 2
                            (release 1)  ; 3
                            (release 0)]  ; 4
                           (ret 2))]))  ; 5

  ; a owns x, and the slice b points to x, so b is read before a is freed.
  (def slice-twin
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  x, region 0
                            (native-of 1 "array")  ; 1
                            (call-of 2 1 [0])  ; 2  a, region 1, holds x
                            (move-of 0 :into 2)  ; 3  a owns x
                            (ref-of :array-slice-from 3 2 0)  ; 4  b, region 2
                            (length-of 4 3)  ; 5
                            (release 3)  ; 6
                            (release 2)]  ; 7
                           (ret 4))]))  ; 8
  {:freeze-twin freeze-twin
   :gives gives
   :pushes pushes
   :slice-twin slice-twin
   :sliced sliced
   :suspends suspends
   :suspends-native suspends-native})
