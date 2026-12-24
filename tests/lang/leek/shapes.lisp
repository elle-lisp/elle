(elle/epoch 22)
; audited: 2026-12-24
; The clean units of leek's tests that make a set or a leaf at a native's call: leek gives each of them no verdict.
; src/leek/plant.md
; tests/lang/overview.md

(fn []
  (def {:call-of call-of
        :const-of const-of
        :function function
        :has-of has-of
        :kind-of kind-of
        :make-block make-block
        :move-of move-of
        :native-of native-of
        :op-of op-of
        :release release
        :ret ret
        :template-of template-of} ((import "./helpers")))

  (defn set-made [kind &opt maker]
    "A function that makes the set s of 1 and 2 by the native MAKER, set where
   the call names none, and returns what the kind KIND reads of s."
    (function [(make-block 0
                           [(const-of 0 1)  ; 0
                            (const-of 1 2)  ; 1
                            (native-of 2 (or maker "set"))  ; 2
                            (call-of 3 2 [0 1])  ; 3  s, region 0
                            (kind-of kind 4 3)  ; 4
                            (release 3)]  ; 5
                           (ret 4))]))  ; 6

  ; s holds the pointer to x, and owns x once x moves there. The register lets
  ; go of x, so s alone reaches x until the release of s frees both.
  (def set-holds
    (function [(make-block 0
                           [(template-of 0 "ab, a leaf of text")  ; 0  x, region 0
                            (native-of 1 "set")  ; 1
                            (call-of 2 1 [0])  ; 2  s, region 1, holds x
                            (move-of 0 :into 2)  ; 3  s owns x
                            (has-of 3 2 0)  ; 4
                            (const-of 0 nil)  ; 5  the register lets go of x
                            (release 2)]  ; 6  frees s and x
                           (ret 3))]))  ; 7

  (defn string-of [instrs regs &opt maker]
    "A function that runs INSTRS, which leave the register 0 holding 1, then
   calls the native MAKER, string where the call names none, on the registers
   REGS into t. It returns whether t equals \"1abcdefghij\", and releases t,
   the string it compares t with, and the register 1."
    (function [(make-block 0
                           (concat instrs
                                   [(native-of 2 (or maker "string"))
                                    (call-of 3 2 regs)  ; t
                                    (template-of 4 "1abcdefghij")
                                    (op-of :compare 5 :eq 3 4) (release 3)
                                    (release 4) (release 1)]) (ret 5))]))

  ; string reads 1 and :abcdefghij, and its leaf holds what it reads.
  (def stringed (string-of [(const-of 0 1) (const-of 1 :abcdefghij)] [0 1]))

  ; string/fuse reads the same two values, and answers the same text.
  (def fused
    (string-of [(const-of 0 1) (const-of 1 :abcdefghij)] [0 1] "string/fuse"))

  ; string reads the string x, at an argument it embeds none of.
  (def string-borrows
    (string-of [(const-of 0 1) (template-of 1 "abcdefghij")] [0 1]))

  ; bytes makes b, then c of b, and c is new bytes equal to b.
  (def byted
    (function [(make-block 0
                           [(const-of 0 97)  ; 0
                            (native-of 1 "bytes")  ; 1
                            (call-of 2 1 [0])  ; 2  b, region 0
                            (call-of 3 1 [2])  ; 3  c, region 1
                            (op-of :compare 4 :eq 2 3)  ; 4
                            (release 2)  ; 5
                            (release 3)]  ; 6
                           (ret 4))]))  ; 7
  {:byted byted
   :fused fused
   :set-holds set-holds
   :set-made set-made
   :string-borrows string-borrows
   :stringed stringed})
