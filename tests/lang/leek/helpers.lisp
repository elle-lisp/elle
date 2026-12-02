(elle/epoch 22)
; audited: 2026-12-02
; The module leek's test files share: leek itself, the builders of a hand-built unit, and the check of an answer.
; src/leek/overview.md
; tests/lang/overview.md

(fn []
  (def {:leek leek} ((import "../../../src/leek/leek")))
  (def {:function function :make-block make-block}
    ((import "../../../docs/spec/points.md")))

  (defn array-of [dst elements]
    "A MakeArrayMut of ELEMENTS into the register DST."
    {:kind :make-array-mut :dst dst :elements elements})

  (defn const-of [dst value]
    "A Const of VALUE into the register DST."
    {:kind :const :dst dst :value value})

  (defn pair-of [dst head tail]
    "A List of the registers HEAD and TAIL into the register DST."
    {:kind :list :dst dst :head head :tail tail})

  (defn part-of [kind dst pair]
    "A First or a Rest, as KIND says, of the register PAIR into the register DST."
    {:kind kind :dst dst :pair pair})

  (defn release [v]
    "A Release of the register V."
    {:kind :release :value v})

  (defn length-of [dst src]
    "A Length of the register SRC into the register DST."
    {:kind :length :dst dst :src src})

  (defn value-of [dst value]
    "A ValueConst of VALUE into the register DST."
    {:kind :value-const :dst dst :value value})

  (defn native-of [dst name]
    "A ValueConst of the native NAME into the register DST."
    (value-of dst
              (get (first (filter (fn [p] (= (get p :name) name))
                                  (compile/primitives))) :fn)))

  (defn template-of [dst template]
    "A MaterializeConst of TEMPLATE into the register DST."
    {:kind :materialize-const :dst dst :template template})

  (defn call-of [dst func args]
    "A Call of the register FUNC on the registers ARGS, into the register DST."
    {:kind :call :dst dst :func func :args args})

  (defn tail-call-of [dst func args]
    "A TailCall of the register FUNC on the registers ARGS, into the register DST."
    {:kind :tail-call :dst dst :func func :args args})

  (defn suspending-call-of [dst func args]
    "A SuspendingCall of the register FUNC on the registers ARGS, into the
   register DST."
    {:kind :suspending-call :dst dst :func func :args args})

  (defn push-of [dst array value]
    "An ArrayMutPush of the register VALUE onto the register ARRAY, into the
   register DST."
    {:kind :array-mut-push :dst dst :array array :value value})

  (defn param-of [dst index]
    "A Param of the parameter INDEX into the register DST."
    {:kind :param :dst dst :index index})

  (defn closure-of [dst id captures]
    "A MakeClosure of the function ID over the registers CAPTURES into the register DST."
    {:kind :make-closure :dst dst :closure-id id :captures captures})

  (defn move-of [v &named into]
    "A Move of the register V into the register INTO, or to the fiber without INTO."
    (if (nil? into) {:kind :move :value v} {:kind :move :value v :into into}))

  (defn pop-of [dst src]
    "A Pop of the last element of the register SRC into the register DST."
    {:kind :pop :dst dst :src src})

  (defn capture-of [dst index]
    "A LoadCaptureRaw of the capture INDEX into the register DST."
    {:kind :load-capture-raw :dst dst :index index})

  (defn self-of [dst]
    "A LoadSelf into the register DST."
    {:kind :load-self :dst dst})

  (defn cell-of [dst value]
    "A MakeCaptureCell of the register VALUE into the register DST."
    {:kind :make-capture-cell :dst dst :value value})

  (defn load-of [dst cell]
    "A LoadCaptureCell of the register CELL into the register DST."
    {:kind :load-capture-cell :dst dst :cell cell})

  (defn store-of [cell value]
    "A StoreCaptureCell of the register VALUE into the register CELL."
    {:kind :store-capture-cell :cell cell :value value})

  (defn op-of [kind dst op & regs]
    "An instruction of KIND that runs OP on the registers REGS into the register
   DST: one register is its :src, and two are its :lhs and its :rhs."
    (if (= 1 (length regs))
      {:kind kind :dst dst :op op :src (first regs)}
      {:kind kind :dst dst :op op :lhs (first regs) :rhs (first (rest regs))}))

  (defn identical-of [dst lhs rhs]
    "An Identical of the registers LHS and RHS into the register DST."
    {:kind :identical :dst dst :lhs lhs :rhs rhs})

  (defn kind-of [kind dst src]
    "An instruction of KIND that reads the register SRC into the register DST."
    {:kind kind :dst dst :src src})

  (defn ref-of [kind dst src index]
    "An instruction of KIND that reads the element INDEX of the register SRC
   into the register DST."
    {:kind kind :dst dst :src src :index index})

  (defn has-of [dst obj key]
    "A Has of the register KEY in the register OBJ, into the register DST."
    {:kind :has :dst dst :obj obj :key key})

  (defn key-of [kind dst src key]
    "An instruction of KIND that reads KEY of the register SRC into the register
   DST."
    {:kind kind :dst dst :src src :key key})

  (defn rest-of [dst src keys]
    "A StructRest of the register SRC without KEYS into the register DST."
    {:kind :struct-rest :dst dst :src src :exclude-keys keys})

  (defn bound-of [src]
    "A CheckSignalBound of the register SRC, which allows no signal."
    {:kind :check-signal-bound :src src :allowed-bits ||})

  (defn emit-of [v label &named signal]
    "An Emit of the register V that resumes at the block LABEL, with the signal
   :yield, or SIGNAL where the call names one."
    {:kind :emit
     :signal (if (nil? signal) |:yield| (set signal))
     :value v
     :resume-label label})

  (defn ret [v]
    "A Return of the register V."
    {:kind :return :value v})

  (defn expect-run [answer result verdicts what]
    "Assert that leek's ANSWER returned RESULT and gave VERDICTS, in order."
    (assert (= result (get answer :result)) (string what ": the result"))
    (assert (= verdicts (get answer :verdicts)) (string what ": the verdicts")))

  (defn refusal-of [thunk]
    "The error THUNK raises, which the assertion requires it to raise."
    (def [ok? err] (protect (thunk)))
    (assert (not ok?) "leek raises an error")
    err)

  (defn expect-stop [e reason kind at native what]
    "Assert that the error E is leek's, with REASON, KIND, AT and NATIVE."
    (assert (= [:leek reason kind at native]
               [e:error e:reason e:kind e:at e:native]) what))

  (defn returning [instrs r]
    "A unit of one function, which runs INSTRS and returns the register R."
    [(function [(make-block 0 instrs (ret r))])])

  (defn stop-of [instrs r]
    "The error leek raises on a function of INSTRS that returns the register R."
    (refusal-of (fn [] (leek (returning instrs r)))))

  (defn run-of [unit]
    "Leek's answer for UNIT, or an empty struct where leek raises an error."
    (def [ok? answer] (protect (leek unit)))
    (if ok? answer {}))

  (defn expect-raise [unit at what]
    "Assert that the first fiber of UNIT raises at the point AT: the run ends
   with the signal :error, its payload is the last region the run made, AT
   made that region, and leek sweeps nothing. A leek that stops fails here."
    (def told (run-of unit))
    (def regions (get told :regions []))
    (def n (- (length regions) 1))
    (assert (= [|:error| [:heap n] at []]
               [(get told :signal) (get told :payload)
                (when (>= n 0) (get (get regions n) :made)) (get told :verdicts)])
            what))

  {:array-of array-of
   :bound-of bound-of
   :call-of call-of
   :capture-of capture-of
   :cell-of cell-of
   :closure-of closure-of
   :const-of const-of
   :emit-of emit-of
   :expect-raise expect-raise
   :expect-run expect-run
   :expect-stop expect-stop
   :function function
   :has-of has-of
   :identical-of identical-of
   :key-of key-of
   :kind-of kind-of
   :leek leek
   :length-of length-of
   :load-of load-of
   :make-block make-block
   :move-of move-of
   :native-of native-of
   :op-of op-of
   :pair-of pair-of
   :param-of param-of
   :part-of part-of
   :pop-of pop-of
   :push-of push-of
   :ref-of ref-of
   :refusal-of refusal-of
   :release release
   :rest-of rest-of
   :ret ret
   :returning returning
   :run-of run-of
   :self-of self-of
   :stop-of stop-of
   :store-of store-of
   :suspending-call-of suspending-call-of
   :tail-call-of tail-call-of
   :template-of template-of
   :value-of value-of})
