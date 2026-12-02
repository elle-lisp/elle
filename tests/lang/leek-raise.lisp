(elle/epoch 22)
; audited: 2026-12-02
; A step that raises makes its error value, and parks its fiber where the mask catches :error; a resume then writes into the step that raised.
; src/leek/fibers.md
; src/leek/rules.md
;
; The counter-factuals: a leek that stopped at a raise would fail each case
; here. A leek that parked a raise at the start of its block would run the
; Pop again, and raise at the second resume of `recovers`. One whose resume
; wrote nowhere would return nil from `recovers`. A leek that gave the error
; value to the first fiber would draw :unreached for it at the last Return of
; `recovers`. A leek that made every error value its own would answer false
; for the :message of the host's error, and one that held the host's error
; alone would answer false for the :kind of a Pop's. A leek that caught every
; raise would run past the mask :yield, and one that read a keyword mask
; alone would stop at the mask 1.

(def {:call-of call-of
      :const-of const-of
      :expect-run expect-run
      :expect-stop expect-stop
      :has-of has-of
      :kind-of kind-of
      :leek leek
      :native-of native-of
      :refusal-of refusal-of
      :run-of run-of} ((import "./leek/helpers")))
(def {:pushes-frozen pushes-frozen
      :raising raising
      :reads-no-fiber reads-no-fiber
      :recovers recovers} ((import "./leek/fibers")))

(expect-run (run-of recovers) 9 []
            "a resume after a raise writes its value into the step that raised")

(defn status-of [&named mask]
  "The unit that reads the status of the child of `raising` under MASK."
  (raising [(native-of 6 "fiber/status") (call-of 7 6 [3])] 7 :mask mask))

(expect-run (run-of (status-of)) :paused [] "a raise the mask :error catches")
(expect-run (run-of (status-of :mask 1)) :paused []
            "a raise the mask 1 catches, as try and protect write it")

(each [mask what] in [[:yield "the mask :yield"] [2 "the mask 2"]]
  (expect-stop (refusal-of (fn [] (leek (status-of :mask mask)))) :no-rule
               :pop [0 1] nil (string "a raise that " what " does not catch")))

(expect-run (run-of (raising [(kind-of :type-of 6 5)] 6)) :struct []
            "an error value is a struct")

(defn holds [key &named over]
  "The unit that asks whether the error value of the body OVER holds KEY."
  (raising [(const-of 6 key) (has-of 7 5 6)] 7 :over over))

(each [key over want what] in [[:kind nil true "a Pop's names its kind"]
                               [:message nil false "a Pop's holds no message"]
                               [:message pushes-frozen true
                                "a native's is the host's error"]
                               [:native reads-no-fiber true
                                "a native of a fiber's names the native"]]
  (expect-run (run-of (holds key :over over)) want []
              (string "an error value: " what)))

(println "leek-raise: ok")
