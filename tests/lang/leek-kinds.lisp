(elle/epoch 19)
# audited: 2026-11-29
# Leek runs each kind it has a rule for to the value the kind gives, and stops with an error at a kind it has none for.
# src/leek/overview.md
#
# The counter-factuals: a leek whose First answered the tail would return ()
# from `firsts`, and one whose Rest answered the head would return 1 from
# `rests`. A leek that ignored :cond would take the same arm for 7 and for
# false. A leek that took a pointer for an immediate would answer Length on
# an integer instead of stopping, and a leek that skipped a kind it does not
# know would run past the Get.

(include-file "leek/helpers.lisp")

(defn pair-reader [kind]
  "A function that makes the pair (1) and returns what KIND reads out of it."
  (function [(make-block 0
                         [(const-of 0 1)  # 0
                          (const-of 1 ())  # 1
                          {:kind :list :dst 2 :head 0 :tail 1}  # 2
                          {:kind kind :dst 3 :pair 2}  # 3
                          (release 2)]  # 4
                         (ret 3))]))  # 5
(expect-run (leek [(pair-reader :first)]) 1 [] "First reads the head")
(expect-run (leek [(pair-reader :rest)]) () [] "Rest reads the tail")

# The parameter chooses the arm, and the array holds the parameter and nil.
(def chooses
  (function [(make-block 0
                         [{:kind :param :dst 0 :index 0}  # 0
                          (const-of 1 nil)  # 1
                          (array-of 2 [0 1])  # 2
                          (length-of 3 2)  # 3
                          (release 2)]  # 4
                         {:kind :branch :cond 0 :then-label 1 :else-label 2})  # 5
             (make-block 1 [] (ret 3))  # 6
             (make-block 2 [(const-of 4 :no)] (ret 4))]  # 7 8
            :params 1))
(expect-run (leek [chooses] 7) 2 [] "a true parameter takes the then arm")
(expect-run (leek [chooses] false) :no [] "a false parameter takes the else arm")

(def frees-nothing
  (function [(make-block 0 [(const-of 0 nil) (release 0)] (ret 0))]))
(expect-run (leek [frees-nothing]) nil []
            "a Release of an immediate frees nothing")

(def bad
  (refusal-of (fn []
                (leek [(function [(make-block 0
                                    [(const-of 0 1)  # 0
                                     (length-of 1 0)]  # 1
                                    (ret 1))])]))))
(assert (= [:leek :bad-operand [nil 1]] [bad:error bad:reason bad:at])
        "Length of an immediate stops leek")

(def unruled
  (refusal-of (fn []
                (leek [(function [(make-block 0
                                    [(const-of 0 1)  # 0
                                     {:kind :get :dst 1 :obj 0 :key 0}]  # 1
                                    (ret 1))])]))))
(assert (= [:leek :no-rule :get [nil 1]]
           [unruled:error unruled:reason unruled:kind unruled:at])
        "a kind with no rule stops leek")

(println "leek-kinds: ok")
