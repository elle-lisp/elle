(elle/epoch 19)
# audited: 2026-11-29
# A Call of a native in leek: run it on a deep copy of each argument, and keep of the call what its :spec says.
# src/leek/overview.md

(fn []
  (def {:pointer? pointer? :immediate? immediate? :alloc alloc :store store}
    ((import "./heap")))
  (def {:hosting hosting} ((import "./copy")))

  (def natives (compile/primitives))

  (defn mode-of [spec i]
    "The mode SPEC gives the argument at the position I."
    (def params (get spec :params))
    (if (< i (length params)) (get params i) (get spec :rest)))

  (defn fiberless? [spec]
    "Whether SPEC names no crossing or resumed parameter, and no payload result."
    (and (not (any? (fn [m] (has? |:crosses :resumed| m))
                    (concat (get spec :params) [(get spec :rest)])))
         (match (get spec :result)
           [:payload _] false
           _ true)))

  (defn native-named [name]
    "The native that compile/primitives lists under NAME."
    (get (first (filter (fn [e] (= name (get e :name))) natives)) :fn))

  (defn call [s f vals]
    "Run the call of the step S, whose callee is the native F, on the values
     VALS of its arguments, and answer the value it writes."
    (def heap s:heap)
    (def at s:at)
    (def entry (first (filter (fn [e] (%identical? (get e :fn) f)) natives)))
    (defn stop [reason]
      (s:stop reason :native (get entry :name)))
    (def spec (get entry :spec))
    (when (nil? spec) (stop :no-spec))
    (unless (fiberless? spec) (stop :no-rule))
    (def copies @{})
    (def host (hosting heap copies stop))
    (def args (->array (map host vals)))
    (def [ok? r] (protect (apply f args)))
    (unless ok? (stop :bad-operand))
    (defn back [x]
      "The pointer to the region whose copy X is, or X itself where X is an
       immediate. Any other heap value is one the native made."
      (def n (find (fn [n] (%identical? (get copies n) x)) (keys copies)))
      (cond
        (not (nil? n)) [:heap n]
        (immediate? x) x
        true (stop :no-rule)))
    (defn items [x]
      "The items of the host value X, each read back."
      (if (pair? x)
        [(back (first x)) (back (rest x))]
        (->array (map back x))))
    (each i in (range (length vals))
      (match (mode-of spec i)
        [:stored [:param j]]
          (when (pointer? (get vals j))
            (store heap (get vals j) (items (get args j))))
        _ nil))
    (match (get spec :result)
      :fresh
        (cond
          (pair? r) (alloc heap :pair (items r) at)
          (array? r)
            (alloc heap (if (mutable? r) :array-mut :array) (items r) at)
          true (stop :no-rule))
      [:itself i] (get vals i)
      _ (back r)))

  {:call call :native-named native-named})
