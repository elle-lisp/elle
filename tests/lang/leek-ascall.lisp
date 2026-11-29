(elle/epoch 19)
# audited: 2026-11-29
# Leek runs a Freeze, an ArrayMutPush and a SuspendingCall as a Call, and an ArraySliceFrom makes an array of the elements it reads.
# src/leek/rules.md
#
# The counter-factuals: a leek whose Freeze answered its operand would stop
# `freeze-twin` at the second release as a :twice, and one that made the copy
# own its items would see nothing in `freeze-borrows`. A leek whose
# ArrayMutPush made an array of its own would report it unreached in `pushes`,
# and one that stored nothing would answer 0. A leek that entered the closure
# of a SuspendingCall as a tail call would skip the release after it, and
# report k unreached in `suspends`. A leek whose ArraySliceFrom ignored
# :index would answer 3 for `sliced`, and one that took a mutable array would
# run past the stop. A leek whose slice copied what its elements point to
# would see nothing in `slice-borrows`.

(include-file "leek/helpers.lisp")

(expect-run (leek [freeze-twin]) 1 []
            "a Freeze makes a copy that borrows its items")

# m owns x, and f points to x. The release of m frees x, so the read of f is
# stale.
(def freeze-borrows
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (array-of 1 [0])  # 1  m, region 1
                          (move-of 0 :into 1)  # 2  m owns x
                          (kind-of :freeze 2 1)  # 3  f, region 2, points to x
                          (release 1)  # 4
                          (length-of 3 2)  # 5  reads f
                          (release 2)]  # 6
                         (ret 3))]))  # 7
(expect-run (leek [freeze-borrows]) 1
            [{:verdict :stale :at [nil 5] :reg 2 :region 0 :freed [nil 4]}]
            "a frozen copy read after the owner of what it borrows")

(expect-stop (stop-of [(template-of 0 [1 2]) (kind-of :freeze 1 0)] 1)
             :bad-operand :freeze [nil 1] "%freeze" "a Freeze of an array")
(expect-stop (stop-of [(const-of 0 7) (kind-of :freeze 1 0)] 1) :bad-operand
             :freeze [nil 1] "%freeze" "a Freeze of an immediate")

(expect-run (leek [pushes]) 1 [] "an ArrayMutPush stores into its array")
(expect-stop (stop-of [(template-of 0 [1 2]) (const-of 1 7) (push-of 2 0 1)] 2)
             :bad-operand :array-mut-push [nil 2] "%push-array-mut"
             "an ArrayMutPush onto an array that is not mutable")

(expect-run (leek [suspends gives]) 4 []
            "a SuspendingCall of a closure returns into its frame")
(expect-run (leek [suspends-native]) 0 [] "a SuspendingCall of a native")

(expect-run (leek [sliced]) 2 [] "an ArraySliceFrom reads from its :index on")

(def past
  (function [(make-block 0
                         [(template-of 0 [1 2 3])  # 0  a, region 0
                          (ref-of :array-slice-from 1 0 5)  # 1  b, region 1
                          (length-of 2 1)  # 2
                          (release 1)  # 3
                          (release 0)]  # 4
                         (ret 2))]))  # 5
(expect-run (leek [past]) 0 [] "an ArraySliceFrom past the end is empty")

(expect-run (leek [slice-twin]) 1 []
            "a slice read before the owner of what it borrows")

# a owns x, and b points to x. The release of a frees x, so the read of b is
# stale.
(def slice-borrows
  (function [(make-block 0
                         [(array-of 0 [])  # 0  x, region 0
                          (native-of 1 "array")  # 1
                          (call-of 2 1 [0])  # 2  a, region 1, holds x
                          (move-of 0 :into 2)  # 3  a owns x
                          (ref-of :array-slice-from 3 2 0)  # 4  b, region 2
                          (release 2)  # 5
                          (length-of 4 3)  # 6  reads b
                          (release 3)]  # 7
                         (ret 4))]))  # 8
(expect-run (leek [slice-borrows]) 1
            [{:verdict :stale :at [nil 6] :reg 3 :region 0 :freed [nil 5]}]
            "a slice read after the owner of what it borrows")

(each [instrs what] in [[[(const-of 0 7) (array-of 1 [0])] "a mutable array"]
                        [[(const-of 0 7) (const-of 1 ()) (pair-of 1 0 1)]
                         "a pair"] [[(const-of 1 7)] "an immediate"]]
  (expect-stop (stop-of (concat instrs [(ref-of :array-slice-from 2 1 0)]) 2)
               :bad-operand :array-slice-from [nil (length instrs)] nil
               (string "an ArraySliceFrom of " what)))

(println "leek-ascall: ok")
