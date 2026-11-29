(elle/epoch 19)
# audited: 2026-11-29
# Leek changes an owner at a Move alone, gives a popped value to the fiber at a Move, and stops at a Move the rules refuse.
# src/leek/overview.md
#
# The counter-factuals: a leek that ignored a Move to the fiber would draw
# :stale in `popped`, and a leek whose Pop left the element in its array would
# stop `popped` at that Move. A leek whose Move read neither register would
# give `freed-first` the unreached m alone. A leek that ran every Move would
# stop at none of the refusals, and one that refused a Move of an immediate,
# or of a value the fiber owns to the fiber, would stop `immediates`.

(include-file "leek/helpers.lisp")

# x moves into m, then out of m by a Pop and a Move to the fiber, so the
# release of m leaves y alive.
(def popped
  (function [(make-block 0
                         [(array-of 0 [])  # 0  m, region 0
                          (array-of 1 [])  # 1  x, region 1
                          (native-of 9 "%push-array-mut")  # 2
                          (call-of 3 9 [0 1])  # 3  m holds x
                          (move-of 1 :into 0)  # 4  m owns x
                          (pop-of 4 0)  # 5  y is x
                          (move-of 4)  # 6  the fiber owns y
                          (release 0)  # 7
                          (length-of 5 4)  # 8  reads y
                          (release 4)]  # 9
                         (ret 5))]))  # 10
(expect-run (leek [popped]) 0 [] "a popped value moved to the fiber")

(def popped-kept
  (function [(make-block 0
                         [(array-of 0 [])  # 0  m, region 0
                          (array-of 1 [])  # 1  x, region 1
                          (native-of 9 "%push-array-mut")  # 2
                          (call-of 3 9 [0 1])  # 3
                          (move-of 1 :into 0)  # 4  m owns x
                          (pop-of 4 0)  # 5  y is x, and m still owns it
                          (release 0)  # 6  frees m and y
                          (length-of 5 4)  # 7  reads y
                          (release 4)]  # 8
                         (ret 5))]))  # 9
(expect-run (leek [popped-kept]) 0
            [{:verdict :stale :at [nil 7] :reg 4 :region 1 :freed [nil 6]}
             {:verdict :twice :at [nil 8] :region 1 :freed [nil 6]}]
            "a popped value keeps its owner until a Move")

# A Move reads its value, then its container, and m reaches the freed x.
(def freed-first
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (array-of 1 [0])  # 1  m, region 1
                          (release 0)  # 2
                          (move-of 0 :into 1)  # 3  reads x and m
                          (const-of 2 nil)]  # 4
                         (ret 2))]))  # 5
(expect-run (leek [freed-first]) nil
            [{:verdict :stale :at [nil 3] :reg 0 :region 0 :freed [nil 2]}
             {:verdict :stale :at [nil 3] :reg 1 :region 0 :freed [nil 2]}
             {:verdict :unreached :at [nil 5] :region 1 :made [nil 1]}]
            "a Move uses its value and its container")

(def immediates
  (function [(make-block 0
                         [(const-of 0 1)  # 0
                          (array-of 1 [0])  # 1  m, region 0
                          (move-of 0 :into 1)  # 2  moves nothing
                          (move-of 1)  # 3  changes nothing
                          (length-of 2 1)  # 4
                          (release 1)]  # 5
                         (ret 2))]))  # 6
(expect-run (leek [immediates]) 1 []
            "a Move of an immediate, and to the fiber of what it owns")

(defn move-stop [instrs at what]
  "Assert that leek stops a function of INSTRS with :bad-operand at the Move at AT."
  (expect-stop (refusal-of (fn []
                             (leek [(function [(make-block 0 instrs (ret 0))])])))
               :bad-operand :move [nil at] nil what))

(move-stop [(array-of 0 [])  # 0  x
            (array-of 1 [0])  # 1  m1
            (array-of 2 [0])  # 2  m2
            (move-of 0 :into 1)  # 3  m1 owns x
            (move-of 0 :into 2)]
           4  # 4
           "a Move of a value the fiber does not own")

(move-stop [(array-of 0 [])  # 0  x
            (const-of 1 7)  # 1
            (move-of 0 :into 1)]
           2  # 2
           "a Move into an immediate")

(move-stop [(array-of 0 [])  # 0  x
            (array-of 1 [0])  # 1  m
            (move-of 0 :into 1)  # 2  m owns x
            (move-of 1 :into 0)]
           3  # 3
           "a Move into a region the value owns")

(move-stop [(array-of 0 [])  # 0  m
            (move-of 0 :into 0)]
           1  # 1
           "a Move of a value into itself")

(move-stop [(array-of 0 [])  # 0  x
            (array-of 1 [0])  # 1  m
            (move-of 0 :into 1)  # 2  m owns x
            (move-of 0)]
           3  # 3
           "a Move to the fiber of a value its owner still holds")

(expect-stop (refusal-of (fn []
                           (leek [(function
                                    [(make-block 0
                                       [(array-of 0 [])  # 0
                                        (pop-of 1 0)]  # 1
                                       (ret 1))])]))) :bad-operand :pop [nil 1]
             nil "a Pop of an empty array")

(println "leek-moves: ok")
