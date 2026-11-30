(elle/epoch 19)
# audited: 2026-11-29
# The step a rule runs on, the two tables that join each module's rules, and the run of a node by the rule of its kind.
# src/leek/rules.md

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

  (def instrs
    [((import "./make")) ((import "./read")) ((import "./own"))
     ((import "./plain")) ((import "./call") natives)])
  (def terms [((import "./flow")) (get ((import "./fibers") natives) :ends)])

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
               (unless (has? shapes (shape-of heap v)) (stop :bad-operand))
               v)
     :stop stop})

  (defn run [s term?]
    "Run the step S by the rule of its kind, a terminator's where TERM? and an
     instruction's otherwise: nil, or the effect the rule answers."
    (def rule (get (if term? ends rules) (get s :kind)))
    (when (nil? rule) ((get s :stop) :no-rule))
    (rule s))

  {:join join :step step :run run :rules rules :ends ends})
