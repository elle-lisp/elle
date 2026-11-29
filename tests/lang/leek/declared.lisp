(elle/epoch 19)
# audited: 2026-11-29
# The clean units of leek's tests that call a declared native no other clean unit calls: leek gives each of them no verdict.
# src/leek/plant.md
# tests/lang/overview.md

# %pair's fresh pair holds x, which the fiber still owns.
(def paired
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (const-of 1 ())  # 1
                          (native-of 2 "%pair")  # 2
                          (call-of 3 2 [0 1])  # 3  p, region 1, holds x
                          (part-of :first 4 3)  # 4  y is x
                          (length-of 5 4)  # 5
                          (release 3)  # 6
                          (release 0)]  # 7
                         (ret 5))]))  # 8

# %first answers the head of p, which is read before p frees it.
(def head-twin
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (const-of 1 ())  # 1
                          (pair-of 2 0 1)  # 2  p, region 1
                          (move-of 0 :into 2)  # 3  p owns x
                          (native-of 3 "%first")  # 4
                          (call-of 4 3 [2])  # 5  y is x
                          (length-of 5 4)  # 6
                          (release 2)]  # 7
                         (ret 5))]))  # 8

# %push-array's fresh array holds x twice: once out of a, and once as its
# second argument.
(def appended
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (native-of 1 "array")  # 1
                          (call-of 2 1 [0])  # 2  a, region 1, holds x
                          (native-of 3 "%push-array")  # 3
                          (call-of 4 3 [2 0])  # 4  b, region 2
                          (length-of 5 4)  # 5
                          (release 4)  # 6
                          (release 2)  # 7
                          (release 0)]  # 8
                         (ret 5))]))  # 9

# list's fresh pair holds x, and owns it once x moves there.
(def listed
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (native-of 1 "list")  # 1
                          (call-of 2 1 [0])  # 2  l, region 1, holds x
                          (move-of 0 :into 2)  # 3  l owns x
                          (part-of :first 3 2)  # 4  y is x
                          (length-of 4 3)  # 5
                          (release 2)]  # 6
                         (ret 4))]))  # 7
