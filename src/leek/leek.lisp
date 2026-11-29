(elle/epoch 19)
# audited: 2026-11-29
# Leek: run a unit's entry function on regions held as data, block by block, and answer its result and verdicts.
# src/leek/overview.md

(fn []
  (def {:make-heap make-heap
        :pointer? pointer?
        :check-read check-read
        :sweep sweep} ((import "./heap")))
  (def {:step step :refuse refuse} ((import "./kinds")))

  (defn layout [fun]
    "Each block of FUN by its label, and the point of its first instruction in view order."
    (def blocks @{})
    (def starts @{})
    (def @p 0)
    (each b in (get fun :blocks)
      (put blocks (get b :label) b)
      (put starts (get b :label) p)
      (assign p (+ p (length (get b :instrs)) 1)))
    [blocks starts])

  (defn make-frame [heap args]
    "A frame of registers over HEAP and ARGS. A write over a pointer marks the
     frame, so the run sweeps after the step."
    (def regs @{})
    (def frame @{:heap heap :args args :regs regs :dirty false})
    (put frame :peek (fn [r] (get regs r)))
    (put frame
         :read (fn [r at]
                 (def v (get regs r))
                 (check-read heap r v at)
                 v))
    (put frame
         :write (fn [r v]
                  (when (pointer? (get regs r)) (put frame :dirty true))
                  (put regs r v)))
    frame)

  (defn settle [frame at]
    "Sweep at AT where a step of FRAME wrote over a pointer, with its registers as the roots."
    (when (get frame :dirty)
      (put frame :dirty false)
      (sweep (get frame :heap) (values (get frame :regs)) at)))

  (defn hand [frame blocks label args]
    "Write the values of the registers ARGS into the parameters of the block LABEL, at once."
    (def vs (->array (map (get frame :peek) args)))
    (def params (get (get blocks label) :params []))
    (each i in (range (length params))
      ((get frame :write) (get params i) (get vs i))))

  (defn run-block [frame blocks starts id label]
    "Run the block LABEL of the function ID on FRAME: [:next l] for the block a
     jump enters, or [:done v] for the value a Return gives."
    (def block (get blocks label))
    (def @p (get starts label))
    (each node in (get block :instrs)
      (step frame node [id p])
      (settle frame [id p])
      (assign p (+ p 1)))
    (def term (get block :term))
    (def at [id p])
    (def use (get frame :read))
    (def outcome
      (match (get term :kind)
        :return
          (let [v (use (get term :value) at)]
            (sweep (get frame :heap) [v] at)
            [:done v])
        :jump
          (begin
            (hand frame blocks (get term :target) (get term :args []))
            [:next (get term :target)])
        :branch
          (let [[l xs] (if (use (get term :cond) at)
                         [(get term :then-label) (get term :then-args [])]
                         [(get term :else-label) (get term :else-args [])])]
            (hand frame blocks l xs)
            [:next l])
        k (refuse :no-rule k at)))
    (settle frame at)
    outcome)

  (defn leek [unit & args]
    "Run the entry function of UNIT on ARGS: its :result, and the :verdicts the run gives."
    (def fun (get unit 0))
    (def [blocks starts] (layout fun))
    (def heap (make-heap))
    (def frame (make-frame heap args))
    (def @outcome [:next (get fun :entry)])
    (while (= :next (get outcome 0))
      (assign
        outcome
        (run-block frame blocks starts (get fun :id) (get outcome 1))))
    {:result (get outcome 1) :verdicts (freeze (get heap :verdicts))})

  {:leek leek})
