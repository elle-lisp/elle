(elle/epoch 20)
# audited: 2026-11-30
# The step a rule runs on, the two tables that join each module's rules, and the run of a node by the rule of its kind.
# src/leek/rules.md
# src/leek/fibers.md

(fn [&opt natives]
  (def {:shape-of shape-of} ((import "./heap")))

  (defn refuse [reason kind at native]
    "Stop leek at AT: REASON says why KIND has no meaning there, and NATIVE
     names a Call's native, or is nil."
    (error {:error :leek
            :reason reason
            :kind kind
            :at at
            :native native
            :message (string "leek: " reason " at " kind
                             (if (nil? native) "" (string " of " native)))}))

  (defn join [tables]
    "One table of the rules that TABLES hold, each a struct from a kind to its
     rule. A kind that two of them name is an error."
    (def all @{})
    (each table in tables
      (each kind in (keys table)
        (when (has? all kind)
          (error {:error :leek
                  :reason :two-rules
                  :kind kind
                  :message (string "leek: two rules for " kind)}))
        (put all kind (get table kind))))
    (freeze all))

  (def {:ends fiber-ends :raised raised} ((import "./fibers") natives))
  (def instrs
    [((import "./make")) ((import "./read")) ((import "./own"))
     ((import "./plain")) ((import "./entries")) ((import "./call") natives)])
  (def terms [((import "./flow")) fiber-ends])

  # A kind is an instruction or a terminator, so no kind has a rule in both.
  (join (concat instrs terms))
  (def rules (join instrs))
  (def ends (join terms))

  (defn step [frame node at]
    "The step of NODE at the point AT on FRAME: what a rule reads and writes through."
    (def kind (get node :kind))
    (def heap (get frame :heap))
    (defn stop [reason &named native]
      (refuse reason kind at native))
    (defn raise [&named host native]
      "Leave the rule with a raise whose error value is HOST, the host's own
       error, or leek's error of this kind, which names NATIVE where it is a
       native's. The run catches it, so it is no error of leek."
      (def value
        (cond
          (not (nil? host)) host
          (nil? native) {:error :leek :kind kind}
          true {:error :leek :kind kind :native native}))
      (error {:error :leek
              :reason :raise
              :kind kind
              :at at
              :value value
              :message (string "leek: a raise at " kind)}))
    (defn read [r]
      ((get frame :read) r at))
    (defn use [field]
      (read (get node field)))
    {:node node
     :kind kind
     :at at
     :heap heap
     :frame frame
     :use use
     :uses (fn [field] (->array (map read (get node field))))
     :write (fn [v] ((get frame :write) (get node :dst) v))
     :shaped (fn [field shapes]
               (def v (use field))
               (def shape (shape-of heap v))
               (unless (has? shapes shape)
                 (if (or (= :cell shape) (has? shapes :cell))
                   (stop :bad-operand)
                   (raise)))
               v)
     :raise raise
     :stop stop})

  (defn raise? [e]
    "Whether E, an error a rule raised, is the raise of a step."
    (and (struct? e) (= :leek (get e :error)) (= :raise (get e :reason))))

  (defn run [s term?]
    "Run the step S by the rule of its kind, a terminator's where TERM? and an
     instruction's otherwise: nil, or the effect the rule answers, or the
     :emit of the error value where the rule raises."
    (def rule (get (if term? ends rules) (get s :kind)))
    (when (nil? rule) ((get s :stop) :no-rule))
    (def [ok? e] (protect (rule s)))
    (cond
      ok? e
      (raise? e) (raised s (get e :value))
      true (error e)))

  {:join join :step step :run run :rules rules :ends ends})
