(elle/epoch 19)
# audited: 2026-11-29
# The rule of a Call: run a native on copies of its arguments, and keep of the call what its :spec says.
# src/leek/overview.md

(fn [refuse]
  (def {:pointer? pointer?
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

  (defn immediate? [x]
    "Whether X is an immediate: no heap value of the subject's."
    (or (nil? x) (= () x) (boolean? x) (number? x) (symbol? x) (keyword? x)
        (native-fn? x)))

  (defn copy-of [heap v]
    "A host value that holds the items of the region V points to, in its shape."
    (def items (items-of heap v))
    (match (shape-of heap v)
      :array (apply array items)
      :array-mut (apply @array items)
      :pair (pair (get items 0) (get items 1))))

  (defn call [frame node f at]
    "Run the call NODE at AT on FRAME, whose callee is the native F, and answer the value it writes."
    (def heap (get frame :heap))
    (defn use [r]
      ((get frame :read) r at))
    (def entry (first (filter (fn [e] (identical? (get e :fn) f)) natives)))
    (defn stop [reason]
      (refuse reason (get node :kind) at :native (get entry :name)))
    (def spec (get entry :spec))
    (when (nil? spec) (stop :no-spec))
    (unless (fiberless? spec) (stop :no-rule))
    (def vals (->array (map use (get node :args))))
    (when (any? (fn [v] (= :closure (shape-of heap v))) vals) (stop :no-rule))
    (def copies @{})
    (defn host [v]
      "The copy V's region shares, or V itself where V is an immediate."
      (when (and (pointer? v) (not (has? copies (get v 1))))
        (put copies (get v 1) (copy-of heap v)))
      (if (pointer? v) (get copies (get v 1)) v))
    (def args (->array (map host vals)))
    (def [ok? r] (protect (apply f args)))
    (unless ok? (stop :bad-operand))
    (defn back [x]
      "The pointer to the region whose copy X is, or X itself where X is no heap value of the native's."
      (def hit (filter (fn [n] (identical? (get copies n) x)) (keys copies)))
      (cond
        (not (empty? hit)) [:heap (first hit)]
        (or (pointer? x) (immediate? x)) x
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

  {:call call})
