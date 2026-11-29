(elle/epoch 19)
# audited: 2026-11-29
# A Call of a native in leek: run it on a deep copy of each argument, and keep of the call what its :spec says.
# src/leek/overview.md

(fn []
  (def {:pointer? pointer?
        :immediate? immediate?
        :host-of host-of
        :shape-of shape-of
        :items-of items-of
        :alloc alloc
        :store store} ((import "./heap")))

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
    (defn keep [n c]
      "Record C as the copy of the region N, and answer C."
      (put copies n c)
      c)
    (defn host [v]
      "The host value that stands for V in this call: V itself where it is an
       immediate, or the one copy of the region it points to. The copy of a
       mutable array is recorded before its items are copied, so a cycle ends.
       A closure and a cell have no copy."
      (def n (when (pointer? v) (get v 1)))
      (cond
        (closure? v) (stop :no-rule)
        (nil? n) v
        (has? copies n) (get copies n)
        true
          (let [items (items-of heap v)]
            (match (shape-of heap v)
              :leaf (keep n (host-of heap v))
              :array
                (keep n (apply array (->array (map host items))))
              :pair
                (keep n (pair (host (get items 0)) (host (get items 1))))
              :array-mut
                (let [c (keep n @[])]
                  (each x in items
                    (push c (host x)))
                  c)
              _ (stop :no-rule)))))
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
