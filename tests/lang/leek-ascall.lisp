(elle/epoch 22)
; audited: 2026-12-02
; Leek runs a Freeze, an ArrayMutPush and a SuspendingCall as a Call, and an ArraySliceFrom makes an array of the elements it reads.
; src/leek/rules.md
;
; The counter-factuals: a leek whose Freeze answered its operand would give
; `freeze-twin` a :twice at the second release, and would name m, not x, in
; `freeze-borrows`. A leek whose ArrayMutPush stored nothing would answer 0
; for `pushes`. A leek that entered the closure of a SuspendingCall as a tail
; call would skip the release after it, and report k unreached in `suspends`.
; A leek whose ArraySliceFrom ignored :index would answer 3 for `sliced`, and
; one that took a mutable array would run past the raise. A leek that stopped
; where a native raises would answer no :signal for a Freeze of an array. A
; leek whose ArraySliceFrom answered its operand would give `slice-twin` a
; :twice, and would name a, not x, in `slice-borrows`.

(def {:array-of array-of
      :call-of call-of
      :const-of const-of
      :expect-raise expect-raise
      :expect-run expect-run
      :function function
      :kind-of kind-of
      :leek leek
      :length-of length-of
      :make-block make-block
      :move-of move-of
      :native-of native-of
      :pair-of pair-of
      :push-of push-of
      :ref-of ref-of
      :release release
      :ret ret
      :returning returning
      :template-of template-of} ((import "./leek/helpers")))
(def {:freeze-twin freeze-twin
      :gives gives
      :pushes pushes
      :slice-twin slice-twin
      :sliced sliced
      :suspends suspends
      :suspends-native suspends-native} ((import "./leek/ascall")))

(expect-run (leek [freeze-twin]) 1 []
            "a Freeze makes a copy that borrows its items")

; m owns x, and f points to x. The release of m frees x, so the read of f is
; stale.
(def freeze-borrows
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (array-of 1 [0])  ; 1  m, region 1
                          (move-of 0 :into 1)  ; 2  m owns x
                          (kind-of :freeze 2 1)  ; 3  f, region 2, points to x
                          (release 1)  ; 4
                          (length-of 3 2)  ; 5  reads f
                          (release 2)]  ; 6
                         (ret 3))]))  ; 7
(expect-run (leek [freeze-borrows]) 1
            [{:verdict :stale :at [nil 5] :reg 2 :region 0 :freed [nil 4]}]
            "a frozen copy read after the owner of what it borrows")

(expect-raise (returning [(template-of 0 [1 2]) (kind-of :freeze 1 0)] 1)
              [nil 1] "a Freeze of an array")
(expect-raise (returning [(const-of 0 7) (kind-of :freeze 1 0)] 1) [nil 1]
              "a Freeze of an immediate")

(expect-run (leek [pushes]) 1 [] "an ArrayMutPush stores into its array")
(expect-raise (returning [(template-of 0 [1 2]) (const-of 1 7) (push-of 2 0 1)]
                         2) [nil 2]
              "an ArrayMutPush onto an array that is not mutable")

(expect-run (leek [suspends gives]) 4 []
            "a SuspendingCall of a closure returns into its frame")
(expect-run (leek [suspends-native]) 0 [] "a SuspendingCall of a native")

(expect-run (leek [sliced]) 2 [] "an ArraySliceFrom reads from its :index on")

(def past
  (function [(make-block 0
                         [(template-of 0 [1 2 3])  ; 0  a, region 0
                          (ref-of :array-slice-from 1 0 5)  ; 1  b, region 1
                          (length-of 2 1)  ; 2
                          (release 1)  ; 3
                          (release 0)]  ; 4
                         (ret 2))]))  ; 5
(expect-run (leek [past]) 0 [] "an ArraySliceFrom past the end is empty")

(expect-run (leek [slice-twin]) 1 []
            "a slice read before the owner of what it borrows")

; a owns x, and b points to x. The release of a frees x, so the read of b is
; stale.
(def slice-borrows
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (native-of 1 "array")  ; 1
                          (call-of 2 1 [0])  ; 2  a, region 1, holds x
                          (move-of 0 :into 2)  ; 3  a owns x
                          (ref-of :array-slice-from 3 2 0)  ; 4  b, region 2
                          (release 2)  ; 5
                          (length-of 4 3)  ; 6  reads b
                          (release 3)]  ; 7
                         (ret 4))]))  ; 8
(expect-run (leek [slice-borrows]) 1
            [{:verdict :stale :at [nil 6] :reg 3 :region 0 :freed [nil 5]}]
            "a slice read after the owner of what it borrows")

(each [instrs what] in [[[(const-of 0 7) (array-of 1 [0])] "a mutable array"]
                        [[(const-of 0 7) (const-of 1 ()) (pair-of 1 0 1)]
                         "a pair"] [[(const-of 1 7)] "an immediate"]]
  (expect-raise (returning (concat instrs [(ref-of :array-slice-from 2 1 0)]) 2)
                [nil (length instrs)] (string "an ArraySliceFrom of " what)))

(println "leek-ascall: ok")
