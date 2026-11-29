(elle/epoch 19)
# audited: 2026-11-29
# Leek runs a native on copies of its arguments, and its :spec says which copy goes back, who owns what, and what the result is.
# src/leek/overview.md
#
# The counter-factuals: a leek that left a stored value with the fiber would
# report x unreached at the exit in `stored`, `pushed`, `grown` and
# `inserted`. A leek that made each fresh result own its items would see
# nothing in `frozen`, where m no longer frees x. A leek that dropped the
# copy it wrote back would answer 0 from `pushed` and 1 from `inserted`, and
# one that made a fresh region for `[:itself i]` would answer [:heap 1] from
# `itself`. A leek that read a fresh mutable result as an immutable array
# would stop `grown` at the push. A leek that let a container own itself would
# loop forever in `self`.

(include-file "leek/helpers.lisp")

# array stores x, which the fiber owns, so the release of a frees x.
(def stored
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (native-of 1 "array")  # 1
                          (call-of 2 1 [0])  # 2  a, region 1, owns x
                          (release 2)  # 3
                          (length-of 3 0)]  # 4  reads x
                         (ret 3))]))  # 5
(expect-run (leek [stored]) 0
            [{:verdict :stale :at [nil 4] :reg 0 :region 0 :freed [nil 3]}]
            "a fresh immutable result owns what it stores")

(def stored-twin
  (function [(make-block 0
                         [(array-of 0 []) (native-of 1 "array")
                          (call-of 2 1 [0]) (length-of 3 0) (release 2)] (ret 3))]))
(expect-run (leek [stored-twin]) 0 []
            "an operand read before its owner's release")

# m owns x, so %freeze's array borrows x, and m's release frees it.
(def frozen
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (array-of 1 [0])  # 1  m, region 1, owns x
                          (native-of 2 "%freeze")  # 2
                          (call-of 3 2 [1])  # 3  f, region 2, points to x
                          (release 1)  # 4
                          (length-of 4 3)  # 5  reads f
                          (release 3)]  # 6
                         (ret 4))]))  # 7
(expect-run (leek [frozen]) 1
            [{:verdict :stale :at [nil 5] :reg 3 :region 0 :freed [nil 4]}]
            "a fresh result that borrows an item of its operand")

(def frozen-twin
  (function [(make-block 0
                         [(array-of 0 []) (array-of 1 [0])
                          (native-of 2 "%freeze") (call-of 3 2 [1]) (release 3)
                          (release 1) (const-of 4 nil)] (ret 4))]))
(expect-run (leek [frozen-twin]) nil []
            "a fresh result freed before the owner of what it borrows")

# %push-array-mut stores x into m and answers m itself.
(def pushed
  (function [(make-block 0
                         [(array-of 0 [])  # 0  m, region 0
                          (array-of 1 [])  # 1  x, region 1
                          (native-of 2 "%push-array-mut")  # 2
                          (call-of 3 2 [0 1])  # 3  m owns x
                          (length-of 4 3)  # 4
                          (release 0)  # 5
                          (length-of 5 1)]  # 6  reads x
                         (ret 4))]))  # 7
(expect-run (leek [pushed]) 1
            [{:verdict :stale :at [nil 6] :reg 1 :region 1 :freed [nil 5]}]
            "a value stored into a parameter belongs to it")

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
                          (call-of 5 4 [1 2 3])  # 5  m owns x
                          (length-of 6 1)  # 6
                          (release 1)]  # 7
                         (ret 6))]))  # 8
(expect-run (leek [inserted]) 2 [] "insert's array grows and owns what it holds")

# %first answers the head of p, which p owns.
(def head
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (const-of 1 ())  # 1
                          {:kind :list :dst 2 :head 0 :tail 1}  # 2  p, region 1
                          (native-of 3 "%first")  # 3
                          (call-of 4 3 [2])  # 4  y is x
                          (release 2)  # 5
                          (length-of 5 4)]  # 6  reads y
                         (ret 5))]))  # 7
(expect-run (leek [head]) 0
            [{:verdict :stale :at [nil 6] :reg 4 :region 0 :freed [nil 5]}]
            "an alias result read after its owner's release")

# @array's fresh mutable result owns x, and takes a push.
(def grown
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (native-of 1 "@array")  # 1
                          (call-of 2 1 [0])  # 2  a, region 1, owns x
                          (const-of 3 5)  # 3
                          (native-of 4 "%push-array-mut")  # 4
                          (call-of 5 4 [2 3])  # 5
                          (length-of 6 2)  # 6
                          (release 2)]  # 7
                         (ret 6))]))  # 8
(expect-run (leek [grown]) 2 [] "a fresh mutable result owns its items")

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

# m stores itself, and the release of x walks the owners of every region.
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
(expect-run (leek [self]) nil [] "a container stored into itself")

(println "leek-natives: ok")
