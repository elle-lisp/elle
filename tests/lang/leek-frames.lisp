(elle/epoch 19)
# audited: 2026-11-29
# Leek runs each call to a closure in a frame of its own, and the frames on the stack and their closures are the roots.
# src/leek/overview.md
#
# The counter-factuals: a leek that swept a callee's return with the result
# alone would report a and k there in `drops-twin`, and one that swept at the
# entry's return alone would report `holds`'s region 2 at [nil 6]. A leek that
# ran on after a TailCall into a closure would answer 99 from `tails`, and one
# that left the closures out of the roots would report k at [0 3]. One that
# kept the TailCall's frame below its callee would report nothing at [0 1] in
# `ends-kept`. A leek that ended the frame at a TailCall to a native would
# answer the array, not its length. A leek with one set of registers for all
# frames would answer 3 from `walks`, the head of the innermost list. A leek
# that ignored a closure's parameter count would answer 1, not stop.

(include-file "leek/helpers.lisp")

# Closure 0 makes an array, and drops it.
(def drops
  (function [(make-block 0
                         [(array-of 0 [])  # 0  region 2
                          (const-of 1 nil)]  # 1
                         (ret 1))]  # 2
            :id 0))

# The entry function holds a and k while the callee runs.
(def holds
  (function [(make-block 0
                         [(array-of 0 [])  # 0  a, region 0
                          (closure-of 1 0 [])  # 1  k, region 1
                          (call-of 2 1 [])  # 2
                          (release 1)  # 3
                          (length-of 3 0)  # 4
                          (release 0)]  # 5
                         (ret 3))]))  # 6
(expect-run (leek [holds drops]) 0
            [{:verdict :unreached :at [0 2] :region 2 :made [0 0]}]
            "a region a callee drops, at the callee's return")

(def drops-twin
  (function [(make-block 0 [(array-of 0 []) (release 0) (const-of 1 nil)]
                         (ret 1))] :id 0))
(expect-run (leek [holds drops-twin]) 0 []
            "the frames below a callee's return are its roots")

# Closure 0 returns its argument, and frees itself after a write over a pointer.
(def ends
  (function [(make-block 0
                         [(param-of 0 0)  # 0
                          (array-of 1 [])  # 1  region 1
                          (release 1)  # 2
                          (const-of 1 nil)  # 3  writes over a pointer
                          (self-of 2)  # 4
                          (release 2)]  # 5  frees k
                         (ret 0))]  # 6
            :id 0 :params 1))

(def tails
  (function [(make-block 0
                         [(closure-of 0 0 [])  # 0  k, region 0
                          (const-of 1 3)  # 1
                          (tail-call-of 2 0 [1])  # 2
                          (const-of 2 99)]  # 3
                         (ret 2))]))  # 4
(expect-run (leek [tails ends]) 3 []
            "a TailCall's callee returns for its frame, and its closure is a root")

(def ends-kept
  (function [(make-block 0 [(param-of 0 0)] (ret 0))] :id 0 :params 1))
(expect-run (leek [tails ends-kept]) 3
            [{:verdict :unreached :at [0 1] :region 0 :made [nil 0]}]
            "a TailCall's frame ends as it enters the closure")

(def native-tail
  (function [(make-block 0
                         [(native-of 0 "array")  # 0
                          (tail-call-of 1 0 [])  # 1  region 0
                          (length-of 2 1)  # 2
                          (release 1)]  # 3
                         (ret 2))]))  # 4
(expect-run (leek [native-tail]) 0 [] "a TailCall to a native runs on")

# Closure 0 calls itself on the tail of its list, then answers its list's head.
(def heads
  (function [(make-block 0
                         [(param-of 0 0)  # 0  xs
                          {:kind :rest :dst 1 :pair 0}]  # 1
                         {:kind :branch :cond 1 :then-label 1 :else-label 2})  # 2
             (make-block 1
                         [(self-of 2)  # 3
                          (call-of 3 2 [1])]  # 4
                         {:kind :jump :target 2})  # 5
             (make-block 2
                         [{:kind :first :dst 4 :pair 0}]  # 6
                         (ret 4))]  # 7
            :id 0 :params 1))

(def walks
  (function [(make-block 0
                         [(const-of 0 3)  # 0
                          (const-of 1 nil)  # 1
                          {:kind :list :dst 2 :head 0 :tail 1}  # 2  (3), region 0
                          (const-of 3 2)  # 3
                          {:kind :list :dst 4 :head 3 :tail 2}  # 4  (2 3), region 1
                          (move-of 2 :into 4)  # 5
                          (const-of 5 1)  # 6
                          {:kind :list :dst 6 :head 5 :tail 4}  # 7  (1 2 3), region 2
                          (move-of 4 :into 6)  # 8
                          (closure-of 7 0 [])  # 9  k, region 3
                          (call-of 8 7 [6])  # 10
                          (release 7)  # 11
                          (release 6)]  # 12
                         (ret 8))]))  # 13
(expect-run (leek [walks heads]) 1 []
            "a closure that calls itself, three frames deep")

(expect-stop (refusal-of (fn []
                           (leek [(function
                                    [(make-block 0
                                       [(const-of 0 1)  # 0
                                        (closure-of 1 0 [])  # 1
                                        (call-of 2 1 [0 0])]  # 2
                                       (ret 2))]) ends]))) :bad-operand
             :call [nil 2] nil
             "a call with more arguments than the closure's parameters")

(println "leek-frames: ok")
