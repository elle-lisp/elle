(elle/epoch 19)
# audited: 2026-11-29
# Leek's rules of the natives of a fiber and of an Emit: a fiber value made, resumed and read, and the effect that parks a fiber.
# src/leek/natives.md
# src/leek/overview.md

(fn [&opt natives]
  (def {:alloc alloc
        :region-at region-at
        :items-of items-of
        :shape-of shape-of
        :function-of function-of} ((import "./heap")))
  (def {:native-named native-named} ((import "./natives") natives))

  (defn fiber-of [s v name]
    "The region of the fiber value V, which the step S hands the native NAME.
     Any other value stops leek with :bad-operand."
    (unless (= :fiber (shape-of s:heap v)) (s:stop :bad-operand :native name))
    (region-at s:heap (get v 1)))

  (defn make [s vals]
    "Write a new fiber value over the closure and the mask VALS hand
     fiber/new, with the status :new."
    (defn stop [reason]
      (s:stop reason :native "fiber/new"))
    (unless (= 2 (length vals)) (stop :no-rule))
    (def k (get vals 0))
    (when (closure? k) (stop :no-rule))
    (unless (= :closure (shape-of s:heap k)) (stop :bad-operand))
    (unless (keyword? (get vals 1)) (stop :no-rule))
    (def v (alloc s:heap :fiber [k nil] s:at))
    (def region (region-at s:heap (get v 1)))
    (put region :mask (get vals 1))
    (put region :status :new)
    (s:write v))

  (defn resume [s vals]
    "The effect that resumes the fiber value VALS hand fiber/resume with the
     value after it, or nil. A new fiber's body takes that value where it has
     one parameter."
    (defn stop [reason]
      (s:stop reason :native "fiber/resume"))
    (unless (has? |1 2| (length vals)) (stop :bad-operand))
    (def f (get vals 0))
    (def v (if (= 2 (length vals)) (get vals 1) nil))
    (def region (fiber-of s f "fiber/resume"))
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
      _ (stop :bad-operand)))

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
     that the Emit's :signal does not hold stops leek with :no-rule."
    (def v (s:use :value))
    (def running (get s:heap :running))
    (def signal (get s:node :signal))
    (unless (or (nil? running)
                (has? signal (get (region-at s:heap running) :mask)))
      (s:stop :no-rule))
    {:effect :emit :signal signal :value v :label (get s:node :resume-label)})

  {:rule-of rule-of :ends {:emit emit}})
