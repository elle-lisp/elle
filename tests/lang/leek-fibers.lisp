(elle/epoch 22)
; audited: 2026-12-02
; Leek runs a fiber on a stack of its own: a resume, an Emit and a return move the run between fibers, and a fiber value owns what its fiber owns.
; src/leek/fibers.md
; src/leek/natives.md
;
; The counter-factuals: a leek that dropped the value at a resume block would
; return nil from `staged 2`. A leek that handed a new fiber no value would
; return nil from `first-param`, and would see nothing in `lent`. A leek that
; gave a child's region to the first fiber would see nothing in
; `payload-freed`, where the free of f frees x. A leek that swept no child's
; Return would see nothing in `leaky`. A leek whose free of a fiber value
; freed what its fiber had freed would draw :twice in `handed`, `tidy`,
; `parked` and `released-inside`. A leek whose sweep read no parked frame
; would draw :unreached for x in `parked`. A leek that kept the payload a Move
; takes would answer [:heap 2] from `taken`. A leek that took a keyword mask
; alone would stop at the mask 2, and one that read no bit of an integer mask
; would let the mask 1 catch :yield. A leek that stopped where a native of a
; fiber refuses a value would answer no :signal for a resume of a dead fiber.

(def {:array-of array-of
      :call-of call-of
      :const-of const-of
      :emit-of emit-of
      :expect-raise expect-raise
      :expect-run expect-run
      :expect-stop expect-stop
      :function function
      :leek leek
      :length-of length-of
      :make-block make-block
      :native-of native-of
      :refusal-of refusal-of
      :release release
      :ret ret
      :returning returning
      :run-of run-of} ((import "./leek/helpers")))
(def {:abandoned-twin abandoned-twin
      :body body
      :emits-then-returns emits-then-returns
      :first-param first-param
      :frees-arg frees-arg
      :gives-new gives-new
      :handed handed
      :parked parked
      :parks parks
      :released-inside released-inside
      :spawning spawning
      :staged staged
      :taken taken
      :tidy tidy
      :typed typed} ((import "./leek/fibers")))

(defn stopped [unit]
  "The error leek raises on UNIT."
  (refusal-of (fn [] (leek unit))))

(expect-run (leek (staged 1 nil)) 1 [] "a resume answers what the Emit emits")
(expect-run (leek (staged 2 nil)) 41 []
            "a resume hands its value to the resume block, and answers the return")
(expect-run (leek (staged 0 "fiber/status")) :new [] "a fiber never resumed")
(expect-run (leek (staged 1 "fiber/status")) :paused []
            "a fiber parked at an Emit")
(expect-run (leek (staged 2 "fiber/status")) :dead []
            "a fiber whose body returned")
(expect-run (leek (staged 1 "fiber/value")) 1 [] "the payload of an Emit")
(expect-run (leek (staged 2 "fiber/value")) 41 [] "the payload of a return")
(expect-run (leek first-param) 5 []
            "a new fiber's body takes the resume's value as its parameter")

(expect-raise (staged 3 nil) [nil 9] "a resume of a fiber that is dead")
(expect-stop (stopped [(spawning [(call-of 5 4 [3])] 5)
                       (body [(make-block 0 [(const-of 0 nil)] (ret 0))]
                             :params 2)]) :bad-operand :call [nil 6]
             "fiber/resume" "a new fiber whose body takes two parameters")
(expect-stop (stopped [(spawning [(call-of 5 4 [3])] 5 :mask :error)
                       emits-then-returns]) :no-rule :emit [0 1] nil
             "an Emit that the mask does not catch")
(expect-stop (stopped [(spawning [(call-of 5 4 [3])] 5 :mask 1)
                       emits-then-returns]) :no-rule :emit [0 1] nil
             "an integer mask that sets no bit of the Emit's signal")
(expect-run (run-of [(spawning [(call-of 5 4 [3]) (release 3)] 5 :mask 2)
                     emits-then-returns]) 1 []
            "an integer mask that sets the bit of :yield")

(each name in ["fiber/resume" "fiber/value"]
  (expect-raise (returning [(const-of 0 7) (native-of 1 name) (call-of 2 1 [0])]
                           2) [nil 2]
                (string name " of a value that is no fiber")))
(expect-stop (stopped [(spawning [(native-of 5 "array")  ; 6
                                  (call-of 6 5 [3])] 6)  ; 7
                       emits-then-returns]) :no-rule :call [nil 7] "array"
             "a native handed a fiber value")

(expect-run (leek (typed :type-of)) :fiber [] "the type of a fiber value")
(expect-run (leek (typed :is-fiber)) true [] "a fiber value is a fiber")

; The Emit of the first fiber ends the run, and leek sweeps nothing, so x
; draws no verdict.
(def ends-early
  (leek [(function [(make-block 0
                                [(array-of 0 [])  ; 0  x, region 0
                                 (const-of 1 7)]  ; 1
                                (emit-of 1 1))  ; 2
                    (make-block 1 [] (ret 2) :params [2])])]))
(assert (= [|:yield| 7 [] false]
           [(get ends-early :signal) (get ends-early :payload)
            (get ends-early :verdicts) (has? ends-early :result)])
        "an Emit of the first fiber answers its signal and its payload")

(expect-run (leek handed) nil [] "a value moved into a fiber, which frees it")
(expect-run (leek tidy) nil [] "a child that frees what it made")
(expect-run (leek abandoned-twin) 7 [] "a parked fiber freed with what it holds")
(expect-run (leek parked) 7 []
            "a sweep reaches a parked frame through its fiber")
(expect-run (leek taken) nil [] "a payload taken out of its fiber value")
(expect-run (leek released-inside) :paused []
            "a read of a fiber value reaches no frame of its fiber")

; No Move hands x to the child, so the first fiber still owns x, and both
; fibers free it.
(def lent
  [(spawning [(array-of 5 [])  ; 6  x, region 2
              (call-of 6 4 [3 5])  ; 7  the body frees x
              (release 5)  ; 8
              (release 3)]  ; 9
             6) frees-arg])
(expect-run (leek lent) nil
            [{:verdict :twice :at [nil 8] :region 2 :freed [0 1]}]
            "a value resumed with no Move, and freed in each fiber")

; f owns x, the payload, so the free of f frees x before r is read.
(def payload-freed
  [(spawning [(call-of 5 4 [3])  ; 6  r is x
              (release 3)  ; 7  frees f, k and x
              (length-of 6 5)]  ; 8  reads r
             6) gives-new])
(expect-run (leek payload-freed) 0
            [{:verdict :stale :at [nil 8] :reg 5 :region 2 :freed [nil 7]}]
            "a payload read after its fiber value's release")

; Makes x, region 2, and returns while nothing else reaches x.
(def keeps (body [(make-block 0 [(array-of 0 []) (const-of 1 nil)] (ret 1))]))
(def leaky [(spawning [(call-of 5 4 [3]) (release 3)] 5) keeps])
(expect-run (leek leaky) nil
            [{:verdict :unreached :at [0 2] :region 2 :made [0 0]}]
            "a child that returns while it holds a region")

; The entry function returns 7 alone, so neither f nor what its fiber holds is
; reached.
(def abandoned [(spawning [(call-of 5 4 [3])] 5) parks])
(expect-run (leek abandoned) 7
            [{:verdict :unreached :at [nil 7] :region 0 :made [nil 0]}
             {:verdict :unreached :at [nil 7] :region 1 :made [nil 3]}
             {:verdict :unreached :at [nil 7] :region 2 :made [0 0]}]
            "a parked fiber that nothing frees")

(println "leek-fibers: ok")
