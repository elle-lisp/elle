(elle/epoch 22)
; audited: 2026-12-02
; Leek runs each call to a closure in a frame of its own, and the frames on the stack and their closures are the roots.
; src/leek/overview.md
;
; The counter-factuals: a leek that swept a callee's return with the result
; alone would report a and k there in `drops-twin`, and one that swept at the
; entry's return alone would report `holds`'s region 2 at [nil 6]. A leek that
; ran on after a TailCall into a closure would answer 99 from `tails`, and one
; that left the closures out of the roots would report k at [0 3]. One that
; kept the TailCall's frame below its callee would report nothing at [0 1] in
; `ends-kept`. A leek that ended the frame at a TailCall to a native would
; answer the array, not its length. A leek with one set of registers for all
; frames would answer 3 from `walks`, the head of the innermost list. A leek
; that ignored a closure's parameter count would answer 1, not stop.

(def {:array-of array-of
      :call-of call-of
      :closure-of closure-of
      :const-of const-of
      :expect-run expect-run
      :expect-stop expect-stop
      :function function
      :leek leek
      :make-block make-block
      :param-of param-of
      :refusal-of refusal-of
      :ret ret} ((import "./leek/helpers")))
(def {:drops-twin drops-twin
      :ends ends
      :heads heads
      :holds holds
      :native-tail native-tail
      :tails tails
      :walks walks} ((import "./leek/calls")))

; Closure 0 makes an array, and drops it.
(def drops
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  region 2
                          (const-of 1 nil)]  ; 1
                         (ret 1))]  ; 2
            :id 0))

(expect-run (leek [holds drops]) 0
            [{:verdict :unreached :at [0 2] :region 2 :made [0 0]}]
            "a region a callee drops, at the callee's return")

(expect-run (leek [holds drops-twin]) 0 []
            "the frames below a callee's return are its roots")

(expect-run (leek [tails ends]) 3 []
            "a TailCall's callee returns for its frame, and its closure is a root")

(def ends-kept
  (function [(make-block 0 [(param-of 0 0)] (ret 0))] :id 0 :params 1))
(expect-run (leek [tails ends-kept]) 3
            [{:verdict :unreached :at [0 1] :region 0 :made [nil 0]}]
            "a TailCall's frame ends as it enters the closure")

(expect-run (leek [native-tail]) 0 [] "a TailCall to a native runs on")

(expect-run (leek [walks heads]) 1 []
            "a closure that calls itself, three frames deep")

(expect-stop (refusal-of (fn []
                           (leek [(function
                                    [(make-block 0
                                       [(const-of 0 1)  ; 0
                                        (closure-of 1 0 [])  ; 1
                                        (call-of 2 1 [0 0])]  ; 2
                                       (ret 2))]) ends]))) :bad-operand
             :call [nil 2] nil
             "a call with more arguments than the closure's parameters")

(println "leek-frames: ok")
