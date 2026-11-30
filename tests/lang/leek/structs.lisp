(elle/epoch 19)
# audited: 2026-11-29
# The clean units of leek's tests that make a struct: leek gives each of them no verdict.
# src/leek/plant.md
# tests/lang/overview.md

(defn keyed [key]
  "A function that makes a struct of :k and x, and returns whether the struct
   holds KEY. s owns x once x moves there, and the register lets go of x, so s
   alone reaches x until the release of s frees both."
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (const-of 1 :k)  # 1
                          (native-of 2 "struct")  # 2
                          (call-of 3 2 [1 0])  # 3  s, region 1, holds :k and x
                          (move-of 0 :into 3)  # 4  s owns x
                          (const-of 0 nil)  # 5  the register lets go of x
                          (const-of 4 key)  # 6
                          (has-of 5 3 4)  # 7
                          (release 3)]  # 8  frees s and x
                         (ret 5))]))  # 9

# array takes the struct s, and its array holds the pointer to s.
(def boxed
  (function [(make-block 0
                         [(const-of 0 :k)  # 0
                          (const-of 1 7)  # 1
                          (native-of 2 "struct")  # 2
                          (call-of 3 2 [0 1])  # 3  s, region 0
                          (native-of 4 "array")  # 4
                          (call-of 5 4 [3])  # 5  a, region 1, holds s
                          (ref-of :array-mut-ref-or-nil 6 5 0)  # 6  t is s
                          (identical-of 7 6 3)  # 7
                          (release 5)  # 8
                          (release 3)]  # 9
                         (ret 7))]))  # 10
