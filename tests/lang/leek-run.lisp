(elle/epoch 22)
; audited: 2026-12-02
; Leek takes its arguments as one array, stops a run at its step limit, and lists each region the run made.
; src/leek/overview.md
;
; The counter-factuals: a leek that took each argument loose would hand
; `picks` the array as its first parameter, and would run `(leek [picks] 7)`.
; A leek that ignored :fuel would run `spins` forever, and would run
; `three-steps` to its result under a limit of two. One that counted the
; instructions alone would stop `spins` a step late, at its Jump. One whose
; limit was a step short would stop `three-steps` at its Return under a limit
; of three. A leek that listed the live regions alone would answer one region
; for `mixed`, and one that kept the point of the last free would give [nil 3]
; for its first.

(def {:array-of array-of
      :const-of const-of
      :expect-run expect-run
      :expect-stop expect-stop
      :function function
      :leek leek
      :make-block make-block
      :refusal-of refusal-of
      :release release
      :ret ret} ((import "./leek/helpers")))
(def {:picks picks :three-steps three-steps} ((import "./leek/units")))

(expect-run (leek [picks] [7 8]) 8 [] "the arguments are one array")

(def loose (refusal-of (fn [] (leek [picks] 7))))
(assert (= [:leek :bad-arguments] [(get loose :error) (get loose :reason)])
        "an args that is no array is refused")

(expect-run (leek [three-steps] :fuel 3) nil []
            "a run of as many steps as its limit")
(expect-stop (refusal-of (fn [] (leek [three-steps] [] :fuel 2))) :fuel
             :return [nil 2] nil "a run one step past its limit")

(def mixed
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  region 0
                          (array-of 1 [])  ; 1  region 1
                          (release 0)  ; 2
                          (release 0)]  ; 3  a second free
                         (ret 1))]))  ; 4
(assert (= [{:made [nil 0] :freed [nil 2]} {:made [nil 1] :freed nil}]
           (get (leek [mixed]) :regions))
        "each region, the point that made it, and the point that first freed it")

; Block 0 jumps to itself, so the steps are at the points 0 1 0 1, and on.
(def spins
  (function [(make-block 0
                         [(const-of 0 1)]  ; 0
                         {:kind :jump :target 0})]))  ; 1
(expect-stop (refusal-of (fn [] (leek [spins] :fuel 4))) :fuel :const [nil 0]
             nil "a loop stops at the step after its limit")
(expect-stop (refusal-of (fn [] (leek [spins] :fuel 5))) :fuel :jump [nil 1] nil
             "a terminator is a step")

(println "leek-run: ok")
