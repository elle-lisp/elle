(elle/epoch 19)
# audited: 2026-11-29
# Leek gives :stale where a step reads a value that reaches a freed region, and no verdict where the free follows the read.
# src/leek/overview.md
#
# The counter-factuals: a leek that freed the released region alone would
# leave x alive inside m and see nothing in `owned`, and one that ignored the
# Move would see nothing there either. A leek that looked only at the region a
# register points to would see nothing in `through`, where m2 is alive and
# holds x. A leek that counted a jump's argument as a read would give a second
# verdict in `handed`, at the jump.

(include-file "leek/helpers.lisp")

# x moves into m, so the release of m frees x, and the read of x is stale.
(def owned
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (array-of 1 [0])  # 1  m, region 1
                          (move-of 0 :into 1)  # 2  m owns x
                          (release 1)  # 3
                          (length-of 2 0)]  # 4  reads x
                         (ret 2))]))  # 5
(expect-run (leek [owned]) 0
            [{:verdict :stale :at [nil 4] :reg 0 :region 0 :freed [nil 3]}]
            "an element read after its container's release")

(def owned-twin
  (function [(make-block 0
                         [(array-of 0 []) (array-of 1 [0]) (move-of 0 :into 1)
                          (length-of 2 0) (release 1)] (ret 2))]))
(expect-run (leek [owned-twin]) 0 []
            "an element read before its container's release")

# m1 owns x, and m2 holds a pointer to it. The release of m1 frees x, and the
# read of m2 reaches it.
(def through
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (array-of 1 [0])  # 1  m1, region 1
                          (move-of 0 :into 1)  # 2  m1 owns x
                          (array-of 2 [0])  # 3  m2, region 2, points to x
                          (release 1)  # 4
                          (length-of 3 2)  # 5  reads m2
                          (release 2)]  # 6
                         (ret 3))]))  # 7
(expect-run (leek [through]) 1
            [{:verdict :stale :at [nil 5] :reg 2 :region 0 :freed [nil 4]}]
            "a live container that points into a freed region")

(def through-twin
  (function [(make-block 0
                         [(array-of 0 []) (array-of 1 [0]) (move-of 0 :into 1)
                          (array-of 2 [0]) (length-of 3 2) (release 1)
                          (release 2)] (ret 3))]))
(expect-run (leek [through-twin]) 1 []
            "a container read before the region it points into is freed")

# y is read out of the pair l, which owns x. The release of l frees x, and the
# read of y is stale.
(def borrowed
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (const-of 1 nil)  # 1
                          {:kind :list :dst 2 :head 0 :tail 1}  # 2  l, region 1
                          (move-of 0 :into 2)  # 3  l owns x
                          {:kind :first :dst 3 :pair 2}  # 4  y is x
                          (release 2)  # 5
                          (length-of 4 3)]  # 6  reads y
                         (ret 4))]))  # 7
(expect-run (leek [borrowed]) 0
            [{:verdict :stale :at [nil 6] :reg 3 :region 0 :freed [nil 5]}]
            "a value read out of a pair, used after the pair's release")

# The jump hands the freed x to the parameter 5, and the read of 5 is stale.
(def handed
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (release 0)]  # 1
                         {:kind :jump :target 1 :args [0]})  # 2
             (make-block 1
                         [(length-of 6 5)]  # 3  reads the parameter
                         (ret 6)  # 4
                         :params [5])]))
(expect-run (leek [handed]) 0
            [{:verdict :stale :at [nil 3] :reg 5 :region 0 :freed [nil 1]}]
            "a freed value handed to a block parameter, then read")

(println "leek-stale: ok")
