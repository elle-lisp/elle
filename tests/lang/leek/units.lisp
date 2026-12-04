(elle/epoch 22)
; audited: 2026-12-02
; The clean units of leek's tests that hold one function and call no native: leek gives each of them no verdict.
; src/leek/plant.md
; tests/lang/overview.md

(fn []
  (def {:array-of array-of
        :const-of const-of
        :function function
        :length-of length-of
        :make-block make-block
        :move-of move-of
        :pair-of pair-of
        :param-of param-of
        :part-of part-of
        :release release
        :ret ret} ((import "./helpers")))

  (defn pair-reader [kind]
    "A function that makes the pair (1) and returns what KIND reads out of it."
    (function [(make-block 0
                           [(const-of 0 1)  ; 0
                            (const-of 1 ())  ; 1
                            (pair-of 2 0 1)  ; 2
                            (part-of kind 3 2)  ; 3
                            (release 2)]  ; 4
                           (ret 3))]))  ; 5

  ; The parameter chooses the arm, and the array holds the parameter and nil.
  (def chooses
    (function [(make-block 0
                           [{:kind :param :dst 0 :index 0}  ; 0
                            (const-of 1 nil)  ; 1
                            (array-of 2 [0 1])  ; 2
                            (length-of 3 2)  ; 3
                            (release 2)]  ; 4
                           {:kind :branch :cond 0 :then-label 1 :else-label 2})  ; 5
               (make-block 1 [] (ret 3))  ; 6
               (make-block 2 [(const-of 4 :no)] (ret 4))]  ; 7 8
              :params 1))

  (def frees-nothing
    (function [(make-block 0 [(const-of 0 nil) (release 0)] (ret 0))]))

  (def owner-twin
    (function [(make-block 0
                           [(array-of 0 []) (array-of 1 [0]) (move-of 0 :into 1)
                            (release 1) (const-of 2 nil)] (ret 2))]))

  (def immediates
    (function [(make-block 0
                           [(const-of 0 1)  ; 0
                            (array-of 1 [0])  ; 1  m, region 0
                            (move-of 0 :into 1)  ; 2  moves nothing
                            (move-of 1)  ; 3  changes nothing
                            (length-of 2 1)  ; 4
                            (release 1)]  ; 5
                           (ret 2))]))  ; 6

  (def owned-twin
    (function [(make-block 0
                           [(array-of 0 []) (array-of 1 [0]) (move-of 0 :into 1)
                            (length-of 2 0) (release 1)] (ret 2))]))

  (def through-twin
    (function [(make-block 0
                           [(array-of 0 []) (array-of 1 [0]) (move-of 0 :into 1)
                            (array-of 2 [0]) (length-of 3 2) (release 1)
                            (release 2)] (ret 3))]))

  (def dropped-twin
    (function [(make-block 0 [(array-of 0 []) (length-of 1 0) (release 0)]
                           (ret 1))]))

  ; The result reaches m, and m owns x.
  (def returned
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  x, region 0
                            (array-of 1 [0])  ; 1  m, region 1
                            (move-of 0 :into 1)]  ; 2  m owns x
                           (ret 1))]))  ; 3

  (def again-twin
    (function [(make-block 0 [(const-of 0 true)]
                           {:kind :jump :target 1 :args [0]})
               (make-block 1 [(array-of 2 []) (release 2) (const-of 3 false)]
                           {:kind :branch
                            :cond 1
                            :then-label 1
                            :then-args [3]
                            :else-label 2} :params [1])
               (make-block 2 [(const-of 4 nil)] (ret 4))]))

  ; The function answers its second parameter.
  (def picks (function [(make-block 0 [(param-of 0 1)] (ret 0))] :params 2))

  ; three-steps takes three steps.
  (def three-steps
    (function [(make-block 0 [(const-of 0 nil) (release 0)] (ret 0))]))
  {:again-twin again-twin
   :chooses chooses
   :dropped-twin dropped-twin
   :frees-nothing frees-nothing
   :immediates immediates
   :owned-twin owned-twin
   :owner-twin owner-twin
   :pair-reader pair-reader
   :picks picks
   :returned returned
   :three-steps three-steps
   :through-twin through-twin})
