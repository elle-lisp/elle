(elle/epoch 22)
; audited: 2026-12-02
; Leek's rules of the natives of a fiber and of an Emit, the signals a mask catches, and the effect of a raise.
; src/leek/natives.md
; src/leek/fibers.md

(fn [&opt natives]
  (def {:pointer? pointer?
        :alloc alloc
        :alloc-leaf alloc-leaf
        :region-at region-at
        :items-of items-of
        :shape-of shape-of
        :function-of function-of} ((import "./heap")))
  (def {:native-named native-named} ((import "./natives") natives))

  (defn caught? [mask signal]
    "Whether the integer MASK holds a keyword of the set SIGNAL, by the bit
     the registry gives each keyword. The registry is read at each catch,
     because a module's own data outlives the run."
    (def bits (signals))
    (any? (fn [k]
            (def b (get bits k))
            (and (not (nil? b)) (not (= 0 (bit/and mask (bit/shl 1 b))))))
          (->array signal)))

  (defn catches? [heap signal]
    "Whether the running fiber of HEAP catches SIGNAL: the first fiber hands
     each signal to the run's caller."
    (def running (get heap :running))
    (or (nil? running) (caught? (get (region-at heap running) :mask) signal)))

  (defn fiber-of [s v name]
    "The region of the fiber value V, which the step S hands the native NAME.
     Any other value raises."
    (unless (= :fiber (shape-of s:heap v)) (s:raise :native name))
    (region-at s:heap (get v 1)))

  (defn mask-of [s m]
    "The integer mask of M, a keyword or an integer, which the host's
     fiber/new checks. A mask that points to a region has no rule."
    (when (pointer? m) (s:stop :no-rule :native "fiber/new"))
    (def [ok? w] (protect (fiber/new (fn [] nil) m)))
    (unless ok? (s:raise :host w))
    (fiber/mask w))

  (defn make [s vals]
    "Write a new fiber value over the closure and the mask VALS hand
     fiber/new, with the status :new."
    (defn stop [reason]
      (s:stop reason :native "fiber/new"))
    (unless (= 2 (length vals)) (stop :no-rule))
    (def k (get vals 0))
    (when (closure? k) (stop :no-rule))
    (unless (= :closure (shape-of s:heap k)) (s:raise :native "fiber/new"))
    (def mask (mask-of s (get vals 1)))
    (def v (alloc s:heap :fiber [k nil] s:at))
    (def region (region-at s:heap (get v 1)))
    (put region :mask mask)
    (put region :status :new)
    (s:write v))

  (defn resume [s vals]
    "The effect that resumes the fiber value VALS hand fiber/resume with the
     value after it, or nil, once the old payload is in the step's :out where
     it names one. A new fiber's body takes that value where it has one
     parameter."
    (defn stop [reason]
      (s:stop reason :native "fiber/resume"))
    (unless (has? |1 2| (length vals)) (stop :bad-operand))
    (def f (get vals 0))
    (def v (if (= 2 (length vals)) (get vals 1) nil))
    (def region (fiber-of s f "fiber/resume"))
    (when (and (has? |:new :paused| (get region :status)) (has? s:node :out))
      ((get s:frame :write) (get s:node :out) (get (items-of s:heap f) 1)))
    (match (get region :status)
      :new
        (let [k (get (items-of s:heap f) 0)
              fun (get (get s:frame :funs) (function-of s:heap k))
              n (get fun :params)]
          (unless (has? |0 1| n) (stop :bad-operand))
          {:effect :resume
           :fiber f
           :value v
           :fun fun
           :args (if (= 0 n) [] [v])
           :closure k})
      :paused {:effect :resume :fiber f :value v}
      _ (s:raise :native "fiber/resume")))

  (defn reader [name key]
    "The rule of the native NAME, which writes what KEY names of its one
     fiber value: :payload, or a key of the fiber value's region."
    (fn [s vals]
      (unless (= 1 (length vals)) (s:stop :bad-operand :native name))
      (def region (fiber-of s (get vals 0) name))
      (s:write (if (= :payload key) (get (get region :items) 1) (get region key)))))

  (def rules
    (->array (map (fn [[name rule]] [(native-named name) rule])
                  [["fiber/new" make] ["fiber/resume" resume]
                   ["fiber/value" (reader "fiber/value" :payload)]
                   ["fiber/status" (reader "fiber/status" :status)]])))

  (defn rule-of [f]
    "The rule of the native F where it is a native of a fiber, or nil."
    (def hit (find (fn [e] (%identical? f (get e 0))) rules))
    (when hit (get hit 1)))

  (defn emit [s]
    "The effect that parks the running fiber with the step S's :value. A mask
     that holds no keyword of the Emit's :signal stops leek with :no-rule."
    (def v (s:use :value))
    (def signal (get s:node :signal))
    (unless (catches? s:heap signal) (s:stop :no-rule))
    {:effect :emit :signal signal :value v :label (get s:node :resume-label)})

  (defn raised [s err]
    "The effect that emits ERR, the error value of the step S's raise, from
     a region of its own. The fiber parks after S, and a resume writes into
     S's :dst. A mask that does not catch :error stops leek with :no-rule."
    (unless (catches? s:heap |:error|) (s:stop :no-rule))
    {:effect :emit
     :signal |:error|
     :value (alloc-leaf s:heap err s:at)
     :dst (get s:node :dst)})

  {:rule-of rule-of :ends {:emit emit} :raised raised})
