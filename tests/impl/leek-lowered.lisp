(elle/epoch 22)
; audited: 2026-12-01
; Each kind compile/kinds names has a rule of leek, is refused whatever its fields, or waits for a design to be built.
; src/leek/overview.md
; src/leek/rules.md
; docs/spec/refused.md
;
; A case of a leek test that expects :no-rule passes as well where the kind
; has no rule, so no such test sees a kind the lowerer gains with no rule of
; leek. The counter-factuals: a leek with no rule for Eval, for SyntaxView or
; for a kind of a struct fails here, naming that kind, and so does a kind that
; gains a rule while it still waits.

(def leek-kinds ((import "../../src/leek/kinds")))
(def rules (get leek-kinds :rules))
(def ends (get leek-kinds :ends))
(def refused (get ((import "../../docs/spec/refused.md")) :kinds))

(assert (struct? rules) "leek's kinds answers the table of an instruction")
(assert (struct? ends) "leek's kinds answers the table of a terminator")
(assert (set? refused)
        "refused answers the kinds it refuses whatever their fields")

; The kinds a design names that leek has no rule for yet: the facts of the
; region IR (docs/spec/facts.md) give Thaw and ArrayMutSliceFrom a rule, so the
; verifier no longer refuses them.
(def waiting |:thaw :array-mut-slice-from|)

(def lowered (seq->set (compile/kinds)))
(def ruled (seq->set (concat (keys (or rules {})) (keys (or ends {})))))

(each k in (compile/kinds)
  (assert (or (has? ruled k) (has? (or refused ||) k) (has? waiting k))
          (string "leek has a rule for " k ", or refused or a design names it")))

(each k in waiting
  (assert (has? lowered k) (string "compile/kinds names " k ", which waits"))
  (assert (not (has? ruled k)) (string k " has a rule, and waits no more")))

(println "leek-lowered: ok")
