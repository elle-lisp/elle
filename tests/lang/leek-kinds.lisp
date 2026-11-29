(elle/epoch 19)
# audited: 2026-11-29
# Leek runs each kind it has a rule for to the value the kind gives, stops at a kind with none, and refuses two rules for one kind.
# src/leek/overview.md
#
# The counter-factuals: a leek whose First answered the tail would return ()
# from `firsts`, and one whose Rest answered the head would return 1 from
# `rests`. A leek that ignored :cond would take the same arm for 7 and for
# false. A leek that took a pointer for an immediate would answer Length on
# an integer instead of stopping, and a leek that skipped a kind it does not
# know would run past the Get. A leek with one table for both places would
# return 1 from `early`, and would run `unended` forever. A join that kept the
# later of two rules would answer a table for `twice`, and one that kept the
# first module alone would answer one kind for `apart`.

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
(expect-run (leek [chooses] [7]) 2 [] "a true parameter takes the then arm")
(expect-run (leek [chooses] [false]) :no []
            "a false parameter takes the else arm")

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

(def early
  (refusal-of (fn []
                (leek [(function [(make-block 0
                                    [(const-of 0 1)  # 0
                                     (ret 0)  # 1
                                     (const-of 0 2)]  # 2
                                    (ret 0))])]))))  # 3
(expect-stop early :no-rule :return [nil 1] nil
             "a Return among a block's instructions has no rule")

(def unended
  (refusal-of (fn [] (leek [(function [(make-block 0 [] (const-of 0 1))])]))))
(expect-stop unended :no-rule :const [nil 0] nil
             "an instruction in a terminator's place has no rule")

# Each module of rules is a struct from a kind to its rule, and `join` makes
# one table of them.
(def join (get ((import "../../src/leek/kinds")) :join))
(defn rule [s]
  "A rule that does nothing."
  nil)

(def [joined? twice] (protect (join [{:const rule :list rule} {:const rule}])))
(assert (= [false :leek :two-rules :const]
           [joined? (get twice :error) (get twice :reason) (get twice :kind)])
        "a kind that two modules name is refused")

(def [apart? apart] (protect (join [{:const rule} {:list rule}])))
(assert (and apart? (= 2 (length (keys apart))) (has? apart :const)
             (has? apart :list)) "two modules that share no kind join")

(println "leek-kinds: ok")
