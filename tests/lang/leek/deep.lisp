(elle/epoch 22)
; audited: 2026-11-30
; The clean units of leek's tests whose native reads a copy more than one level deep: leek gives each of them no verdict.
; src/leek/plant.md
; tests/lang/overview.md

; m holds itself after the first push, so the second call copies a cycle.
(def cyclic
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  m, region 0
                          (native-of 1 "%push-array-mut")  ; 1
                          (call-of 2 1 [0 0])  ; 2  m holds m
                          (const-of 3 7)  ; 3
                          (call-of 4 1 [0 3])  ; 4  the copy of m holds itself
                          (length-of 5 4)  ; 5
                          (release 0)]  ; 6
                         (ret 5))]))  ; 7

; m holds x twice, so the frozen array holds the one copy of x twice.
(def two-paths
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (array-of 1 [0 0])  ; 1  m, region 1, holds x twice
                          (kind-of :freeze 2 1)  ; 2  f, region 2
                          (length-of 3 2)  ; 3
                          (release 2)  ; 4
                          (release 1)  ; 5
                          (release 0)]  ; 6
                         (ret 3))]))  ; 7
