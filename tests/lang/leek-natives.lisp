(elle/epoch 19)
# audited: 2026-11-29
# Leek runs a native on copies of its arguments; its :spec says which copy goes back and what the result is, and a Move who owns what.
# src/leek/overview.md
#
# The counter-factuals: a leek that ignored a Move would see no stale read in
# `stored`, `pushed` and `head`, and would report x unreached in
# `stored-twin`, `inserted` and `grown`. A leek that moved a stored value at
# the call would give `unmoved` a stale read in place of the unreached x. A
# leek that made each fresh result own its items would see nothing in
# `frozen`, where m no longer frees x. A leek that dropped the copy it wrote
# back would answer 0 from `pushed` and 1 from `inserted`, and one that made a
# fresh region for `[:itself i]` would answer [:heap 1] from `itself`. A leek
# that read a fresh mutable result as an immutable array would stop `grown` at
# the push. A leek whose free walked every pointer would loop forever in
# `self`.

(include-file "leek/helpers.lisp")

# array stores x into a, and x moves into a, so the release of a frees x.
(def stored
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (native-of 1 "array")  # 1
                          (call-of 2 1 [0])  # 2  a, region 1, holds x
                          (move-of 0 :into 2)  # 3  a owns x
                          (release 2)  # 4
                          (length-of 3 0)]  # 5  reads x
                         (ret 3))]))  # 6
(expect-run (leek [stored]) 0
            [{:verdict :stale :at [nil 5] :reg 0 :region 0 :freed [nil 4]}]
            "a fresh result owns what moves into it")

(def stored-twin
  (function [(make-block 0
                         [(array-of 0 []) (native-of 1 "array")
                          (call-of 2 1 [0]) (move-of 0 :into 2) (length-of 3 0)
                          (release 2)] (ret 3))]))
(expect-run (leek [stored-twin]) 0 []
            "an operand read before its owner's release")

# array stores x into a, and no Move follows, so x stays with the fiber.
(def unmoved
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (native-of 1 "array")  # 1
                          (call-of 2 1 [0])  # 2  a, region 1, holds x
                          (release 2)  # 3
                          (length-of 3 0)]  # 4  reads x
                         (ret 3))]))  # 5
(expect-run (leek [unmoved]) 0
            [{:verdict :unreached :at [nil 5] :region 0 :made [nil 0]}]
            "a call that stores a value moves nothing")

# m owns x, so %freeze's array borrows x, and m's release frees it.
(def frozen
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (array-of 1 [0])  # 1  m, region 1
                          (move-of 0 :into 1)  # 2  m owns x
                          (native-of 2 "%freeze")  # 3
                          (call-of 3 2 [1])  # 4  f, region 2, points to x
                          (release 1)  # 5
                          (length-of 4 3)  # 6  reads f
                          (release 3)]  # 7
                         (ret 4))]))  # 8
(expect-run (leek [frozen]) 1
            [{:verdict :stale :at [nil 6] :reg 3 :region 0 :freed [nil 5]}]
            "a fresh result that borrows an item of its operand")

(def frozen-twin
  (function [(make-block 0
                         [(array-of 0 []) (array-of 1 [0]) (move-of 0 :into 1)
                          (native-of 2 "%freeze") (call-of 3 2 [1]) (release 3)
                          (release 1) (const-of 4 nil)] (ret 4))]))
(expect-run (leek [frozen-twin]) nil []
            "a fresh result freed before the owner of what it borrows")

# %push-array-mut stores x into m and answers m itself, and x moves into m.
(def pushed
  (function [(make-block 0
                         [(array-of 0 [])  # 0  m, region 0
                          (array-of 1 [])  # 1  x, region 1
                          (native-of 2 "%push-array-mut")  # 2
                          (call-of 3 2 [0 1])  # 3  m holds x
                          (move-of 1 :into 0)  # 4  m owns x
                          (length-of 4 3)  # 5
                          (release 0)  # 6
                          (length-of 5 1)]  # 7  reads x
                         (ret 4))]))  # 8
(expect-run (leek [pushed]) 1
            [{:verdict :stale :at [nil 7] :reg 1 :region 1 :freed [nil 6]}]
            "a value moved into the parameter a call stores it into")

(def itself
  (function [(make-block 0
                         [(array-of 0 []) (const-of 1 7)
                          (native-of 2 "%push-array-mut") (call-of 3 2 [0 1])]
                         (ret 3))]))
(expect-run (leek [itself]) [:heap 0] [] "an itself result is its argument")

# insert stores its third argument into its first, at the index of its second.
(def inserted
  (function [(make-block 0
                         [(const-of 0 1)  # 0
                          (array-of 1 [0])  # 1  m, region 0
                          (const-of 2 0)  # 2
                          (array-of 3 [])  # 3  x, region 1
                          (native-of 4 "insert")  # 4
                          (call-of 5 4 [1 2 3])  # 5  m holds x
                          (move-of 3 :into 1)  # 6  m owns x
                          (length-of 6 1)  # 7
                          (release 1)]  # 8
                         (ret 6))]))  # 9
(expect-run (leek [inserted]) 2 []
            "insert's array grows and owns what moves into it")

# %first answers the head of p, which p owns.
(def head
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (const-of 1 ())  # 1
                          {:kind :list :dst 2 :head 0 :tail 1}  # 2  p, region 1
                          (move-of 0 :into 2)  # 3  p owns x
                          (native-of 3 "%first")  # 4
                          (call-of 4 3 [2])  # 5  y is x
                          (release 2)  # 6
                          (length-of 5 4)]  # 7  reads y
                         (ret 5))]))  # 8
(expect-run (leek [head]) 0
            [{:verdict :stale :at [nil 7] :reg 4 :region 0 :freed [nil 6]}]
            "an alias result read after its owner's release")

# @array's fresh mutable result owns x once it moves there, and takes a push.
(def grown
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (native-of 1 "@array")  # 1
                          (call-of 2 1 [0])  # 2  a, region 1, holds x
                          (move-of 0 :into 2)  # 3  a owns x
                          (const-of 3 5)  # 4
                          (native-of 4 "%push-array-mut")  # 5
                          (call-of 5 4 [2 3])  # 6
                          (length-of 6 2)  # 7
                          (release 2)]  # 8
                         (ret 6))]))  # 9
(expect-run (leek [grown]) 2 [] "a fresh mutable result owns what moves into it")

(def dropped
  (function [(make-block 0
                         [(const-of 0 1)  # 0
                          (native-of 1 "list")  # 1
                          (call-of 2 1 [0])  # 2  l, region 0
                          (const-of 3 nil)]  # 3
                         (ret 3))]))  # 4
(expect-run (leek [dropped]) nil
            [{:verdict :unreached :at [nil 4] :region 0 :made [nil 2]}]
            "a fresh result left unfreed, made at its call")

# m holds itself, which needs no Move, and the release of m frees m alone.
(def self
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (array-of 1 [])  # 1  m, region 1
                          (native-of 2 "%push-array-mut")  # 2
                          (call-of 3 2 [1 1])  # 3
                          (release 0)  # 4
                          (release 1)  # 5
                          (const-of 4 nil)]  # 6
                         (ret 4))]))  # 7
(expect-run (leek [self]) nil [] "a container that holds itself")

(println "leek-natives: ok")
