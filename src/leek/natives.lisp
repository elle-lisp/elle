(elle/epoch 22)
; audited: 2026-12-14
; A Call of a native in leek: run it on a deep copy of each argument, check the call against its :spec, and keep what the :spec says.
; src/leek/natives.md

(fn [&opt table]
  (def {:pointer? pointer?
        :inline? inline?
        :immediate? immediate?
        :shape-of shape-of
        :alloc alloc
        :alloc-leaf alloc-leaf
        :store store
        :store-leaf store-leaf} ((import "./heap")))
  (def {:hosting hosting} ((import "./copy")))
  (def {:mode-of mode-of :region-of region-of :parts parts :fitting fitting}
    ((import "./check")))

  ; A caller that hands no table reads the natives of the host.
  (def natives (if (nil? table) (compile/primitives) table))

  (defn fiberless? [spec]
    "Whether SPEC names no crossing or resumed parameter, and no payload result."
    (and (not (any? (fn [m] (has? |:crosses :resumed| m))
                    (concat (get spec :params) [(get spec :rest)])))
         (match (get spec :result)
           [:payload _] false
           _ true)))

  (defn native-named [name]
    "The native that the table of natives lists under NAME."
    (get (first (filter (fn [e] (= name (get e :name))) natives)) :fn))

  (defn embeds? [entry vals]
    "Whether an argument of VALS that the native ENTRY embeds points to a
     region, which a leaf of its result could lie over but holds no pointer to."
    (any? (fn [i] (pointer? (get vals i))) (get entry :embeds [])))

  (defn call [s f vals]
    "Run the call of the step S, whose callee is the native F, on the values
     VALS of its arguments, and answer the value it writes. A native that
     raises raises its error at S."
    (def heap s:heap)
    (def at s:at)
    (def entry (first (filter (fn [e] (%identical? (get e :fn) f)) natives)))
    (defn stop [reason]
      (s:stop reason :native (get entry :name)))
    (def declared (get entry :spec))
    (def by-type (get entry :by-type))
    (when (and (nil? declared) (nil? by-type)) (stop :no-spec))
    (unless (or (nil? declared) (fiberless? declared)) (stop :no-rule))
    (def copies @{})
    (def host (hosting heap copies stop))
    (def args (->array (map host vals)))
    ; A native that declares by type reads the signature for its first
    ; argument's type, which its copy has.
    (def spec (or declared (get by-type (type-of (get args 0)))))
    (when (nil? spec) (stop :no-spec))
    (unless (fiberless? spec) (stop :no-rule))
    (def fits? (fitting heap spec vals copies))
    (def [ok? r] (protect (apply f args)))
    (unless ok? (s:raise :host r))
    (unless (fits? r) (stop :bad-spec))
    (defn back [x]
      "The pointer to the region whose copy X is, or X itself where X is an
       immediate. Any other heap value is one the native made."
      (def n (region-of copies x))
      (cond
        (not (nil? n)) [:heap n]
        (immediate? x) x
        true (stop :no-rule)))
    (defn items [x]
      "The items of the host value X, each read back."
      (->array (map back (parts x))))
    (each i in (range (length vals))
      (match (mode-of spec i)
        [:stored [:param j]]
          (let [v (get vals j)]
            (cond
              (not (pointer? v)) nil
              (= :leaf (shape-of heap v)) (store-leaf heap v (get args j))
              true
                (store heap v (items (get args j)))))
        _ nil))
    (match (get spec :result)
      :fresh
        (cond
          (inline? r) r
          (pair? r) (alloc heap :pair (items r) at)
          (array? r)
            (alloc heap (if (mutable? r) :array-mut :array) (items r) at)
          (struct? r)
            (alloc heap (if (mutable? r) :struct-mut :struct) (items r) at)
          (set? r)
            (alloc heap (if (mutable? r) :set-mut :set) (items r) at)
          (or (string? r) (bytes? r))
            (if (embeds? entry vals) (stop :no-rule) (alloc-leaf heap r at))
          true (stop :no-rule))
      [:itself i] (get vals i)
      _ (back r)))

  {:call call :native-named native-named})
