(elle/epoch 22)
; audited: 2026-12-02
; The clean units of leek's tests that call a closure, as the functions of each: an entry function and the closure it calls.
; src/leek/plant.md
; tests/lang/overview.md

(fn []
  (def {:array-of array-of
        :call-of call-of
        :capture-of capture-of
        :closure-of closure-of
        :const-of const-of
        :function function
        :length-of length-of
        :make-block make-block
        :move-of move-of
        :native-of native-of
        :pair-of pair-of
        :param-of param-of
        :part-of part-of
        :release release
        :ret ret
        :self-of self-of
        :tail-call-of tail-call-of} ((import "./helpers")))

  ; Closure 0 pairs its capture with its argument.
  (def pairs-up
    (function [(make-block 0
                           [(param-of 0 0)  ; 0
                            (capture-of 1 0)  ; 1
                            (pair-of 2 1 0)]  ; 2
                           (ret 2))]  ; 3
              :id 0 :params 1 :captures ['c]))

  (defn caller [kind]
    "An entry function that calls pairs-up over 7 on 1, and returns what KIND reads out of the pair."
    (function [(make-block 0
                           [(const-of 0 7)  ; 0
                            (closure-of 1 0 [0])  ; 1  k, region 0
                            (const-of 2 1)  ; 2
                            (call-of 3 1 [2])  ; 3  p, region 1
                            (part-of kind 4 3)  ; 4
                            (release 3)  ; 5
                            (release 1)]  ; 6
                           (ret 4))]))  ; 7

  ; Closure 0 answers the length of its capture.
  (def measures
    (function [(make-block 0
                           [(capture-of 0 0)  ; 0
                            (length-of 1 0)]  ; 1
                           (ret 1))]  ; 2
              :id 0 :captures ['a]))

  ; k borrows a, so the release of k leaves a to a release of its own.
  (def borrows
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  a, region 0
                            (closure-of 1 0 [0])  ; 1  k, region 1
                            (call-of 2 1 [])  ; 2
                            (release 1)  ; 3
                            (length-of 3 0)  ; 4  reads a
                            (release 0)]  ; 5
                           (ret 3))]))  ; 6

  ; a moves into k at its last direct read, so the release of k frees a.
  (def moved-in
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  a, region 0
                            (closure-of 1 0 [0])  ; 1  k, region 1
                            (length-of 2 0)  ; 2
                            (move-of 0 :into 1)  ; 3  k owns a
                            (call-of 3 1 [])  ; 4
                            (release 1)]  ; 5
                           (ret 3))]))  ; 6

  (def runs-k
    (function [(make-block 0
                           [(const-of 0 4)  ; 0
                            (closure-of 1 0 [0])  ; 1  k, region 0
                            (call-of 2 1 [])]  ; 2
                           (ret 2))]))  ; 3

  (def frees-self-twin
    (function [(make-block 0 [(capture-of 1 0) (self-of 0) (release 0)] (ret 1))]
              :id 0 :captures ['c]))

  ; The entry function holds a and k while the callee runs.
  (def holds
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  a, region 0
                            (closure-of 1 0 [])  ; 1  k, region 1
                            (call-of 2 1 [])  ; 2
                            (release 1)  ; 3
                            (length-of 3 0)  ; 4
                            (release 0)]  ; 5
                           (ret 3))]))  ; 6

  (def drops-twin
    (function [(make-block 0 [(array-of 0 []) (release 0) (const-of 1 nil)]
                           (ret 1))] :id 0))

  ; Closure 0 returns its argument, and frees itself after a write over a pointer.
  (def ends
    (function [(make-block 0
                           [(param-of 0 0)  ; 0
                            (array-of 1 [])  ; 1  region 1
                            (release 1)  ; 2
                            (const-of 1 nil)  ; 3  writes over a pointer
                            (self-of 2)  ; 4
                            (release 2)]  ; 5  frees k
                           (ret 0))]  ; 6
              :id 0 :params 1))

  (def tails
    (function [(make-block 0
                           [(closure-of 0 0 [])  ; 0  k, region 0
                            (const-of 1 3)  ; 1
                            (tail-call-of 2 0 [1])  ; 2
                            (const-of 2 99)]  ; 3
                           (ret 2))]))  ; 4

  (def native-tail
    (function [(make-block 0
                           [(native-of 0 "array")  ; 0
                            (tail-call-of 1 0 [])  ; 1  region 0
                            (length-of 2 1)  ; 2
                            (release 1)]  ; 3
                           (ret 2))]))  ; 4

  ; Closure 0 calls itself on the tail of its list, then answers its list's head.
  (def heads
    (function [(make-block 0
                           [(param-of 0 0)  ; 0  xs
                            (part-of :rest 1 0)]  ; 1
                           {:kind :branch :cond 1 :then-label 1 :else-label 2})  ; 2
               (make-block 1
                           [(self-of 2)  ; 3
                            (call-of 3 2 [1])]  ; 4
                           {:kind :jump :target 2})  ; 5
               (make-block 2
                           [(part-of :first 4 0)]  ; 6
                           (ret 4))]  ; 7
              :id 0 :params 1))

  (def walks
    (function [(make-block 0
                           [(const-of 0 3)  ; 0
                            (const-of 1 nil)  ; 1
                            (pair-of 2 0 1)  ; 2  (3), region 0
                            (const-of 3 2)  ; 3
                            (pair-of 4 3 2)  ; 4  (2 3), region 1
                            (move-of 2 :into 4)  ; 5
                            (const-of 5 1)  ; 6
                            (pair-of 6 5 4)  ; 7  (1 2 3), region 2
                            (move-of 4 :into 6)  ; 8
                            (closure-of 7 0 [])  ; 9  k, region 3
                            (call-of 8 7 [6])  ; 10
                            (release 7)  ; 11
                            (release 6)]  ; 12
                           (ret 8))]))  ; 13
  {:borrows borrows
   :caller caller
   :drops-twin drops-twin
   :ends ends
   :frees-self-twin frees-self-twin
   :heads heads
   :holds holds
   :measures measures
   :moved-in moved-in
   :native-tail native-tail
   :pairs-up pairs-up
   :runs-k runs-k
   :tails tails
   :walks walks})
