(elle/epoch 19)
# audited: 2026-11-29
# Leek runs each kind it has a rule for to the value the kind gives, stops at a kind with none, and refuses two rules for one kind.
# src/leek/rules.md
#
# The counter-factuals: a leek whose First answered the tail would return ()
# from `firsts`, and one whose Rest answered the head would return 1 from
# `rests`. A leek that ignored :cond would take the same arm for 7 and for
# false. A leek that took a pointer for an immediate would answer Length on
# an integer instead of stopping, and a leek that skipped a kind it does not
# know would run past the Get. A leek with one table for both places would
# return 1 from `early`, and would run `unended` forever. A leek with no rule
# for an Unreachable would give `dead` the reason :no-rule. A join that kept the
# later of two rules would answer a table for `twice`, and one that kept the
# first module alone would answer one kind for `apart`. A SyntaxView that made
# a region would answer false for `viewed`, and one that read its register
# around the first invariant would give `stale-view` no verdict. A leek with
# no rule for a MatchFail would give `unmatched` the reason :no-rule. The case
# of an Eval passes where Eval has no rule, and tests/impl/leek-lowered.lisp
# fails there.

(include-file "leek/helpers.lisp")

(expect-run (leek [(pair-reader :first)]) 1 [] "First reads the head")
(expect-run (leek [(pair-reader :rest)]) () [] "Rest reads the tail")

(expect-run (leek [chooses] [7]) 2 [] "a true parameter takes the then arm")
(expect-run (leek [chooses] [false]) :no []
            "a false parameter takes the else arm")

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

(def dead
  (refusal-of (fn []
                (leek [(function [(make-block 0 [(const-of 0 1)]
                                    {:kind :unreachable})])]))))
(expect-stop dead :bad-operand :unreachable [nil 1] nil
             "an Unreachable that the run meets")

(defn ran [fun]
  "Leek's answer for a unit of FUN alone, or an empty struct where leek raises."
  (def [ok? answer] (protect (leek [fun])))
  (if ok? answer {}))

(expect-run (ran (function [(make-block 0
                                        [(const-of 0 7)  # 0
                                         (kind-of :syntax-view 1 0)]  # 1
                                        (ret 1))])) 7 []
            "a SyntaxView of an immediate writes it")

(def viewed
  (function [(make-block 0
                         [(array-of 0 [])  # 0  region 0
                          (kind-of :syntax-view 1 0)  # 1
                          (identical-of 2 0 1)  # 2
                          (release 0)]  # 3
                         (ret 2))]))  # 4
(expect-run (ran viewed) true [] "a SyntaxView writes the pointer it reads")

(def stale-view
  (function [(make-block 0
                         [(array-of 0 [])  # 0  region 0
                          (release 0)  # 1
                          (kind-of :syntax-view 1 0)  # 2
                          (const-of 2 nil)]  # 3
                         (ret 2))]))  # 4
(expect-run (ran stale-view) nil
            [{:verdict :stale :at [nil 2] :reg 0 :region 0 :freed [nil 1]}]
            "a SyntaxView reads its register")

(def unmatched (stop-of [(const-of 0 7) (kind-of :match-fail 1 0)] 1))
(expect-stop unmatched :bad-operand :match-fail [nil 1] nil
             "a MatchFail stops leek, which raises nothing yet")

(def evaluated
  (stop-of [(const-of 0 1) (const-of 1 nil) {:kind :eval :dst 2 :expr 0 :env 1}]
           2))
(expect-stop evaluated :no-rule :eval [nil 2] nil
             "an Eval stops leek, which holds no compiler")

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
