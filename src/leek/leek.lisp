(elle/epoch 19)
# audited: 2026-11-29
# Leek: run a unit's entry function on regions held as data, a step at a time over a stack of frames, and answer its result and verdicts.
# src/leek/overview.md

(fn []
  (def {:make-heap make-heap :sweep sweep} ((import "./heap")))
  (def {:functions functions :make-frame make-frame :roots roots :settle settle}
    ((import "./frames")))
  (def {:step step :refuse refuse} ((import "./kinds")))

  (defn hand [frame label args]
    "Write the values of the registers ARGS into the parameters of the block
     LABEL of FRAME, at once, and run that block from its start."
    (def vs (->array (map (get frame :peek) args)))
    (def params (get (get (get frame :blocks) label) :params []))
    (each i in (range (length params))
      ((get frame :write) (get params i) (get vs i)))
    (put frame :label label)
    (put frame :i 0))

  (defn finish [heap stack v at]
    "End the frame on top of STACK with the value V at AT: [:done v] for the
     last frame on STACK, or nil once V is written into the frame below."
    (def frame (pop stack))
    (if (empty? stack)
      (begin
        (sweep heap [v] at)
        [:done v])
      (let [below (last stack)]
        ((get below :write) (get frame :dst) v)
        (put below :dirty false)
        (sweep heap (roots stack) at)
        nil)))

  (defn enter [heap stack frame e dst at]
    "Push the frame the call E enters, which returns into the register DST of
     FRAME. A tail call ends FRAME first, and the new frame returns where FRAME
     would have."
    (def back (if (get e :tail) (get (pop stack) :dst) dst))
    (push stack
          (make-frame heap (get frame :funs) (get e :fun) (get e :args)
                      (get e :closure) back))
    (when (get e :tail) (sweep heap (roots stack) at)))

  (defn terminate [heap stack frame term at]
    "Run the terminator TERM of FRAME at AT: [:done v] where the run ends, or nil."
    (def use (fn [r] ((get frame :read) r at)))
    (match (get term :kind)
      :return
        (finish heap stack (use (get term :value)) at)
      :jump
        (begin
          (hand frame (get term :target) (get term :args []))
          (settle heap stack at)
          nil)
      :branch
        (let [[l xs] (if (use (get term :cond))
                       [(get term :then-label) (get term :then-args [])]
                       [(get term :else-label) (get term :else-args [])])]
          (hand frame l xs)
          (settle heap stack at)
          nil)
      k (refuse :no-rule k at)))

  (defn tick [heap stack]
    "Run the next step of the frame on top of STACK: [:done v] where the run ends, or nil."
    (def frame (last stack))
    (def block (get (get frame :blocks) (get frame :label)))
    (def i (get frame :i))
    (def at
      [(get (get frame :fun) :id)
       (+ (get (get frame :starts) (get frame :label)) i)])
    (if (< i (length (get block :instrs)))
      (let [node (get (get block :instrs) i)
            e (step frame node at)]
        (put frame :i (+ i 1))
        (if (nil? e)
          (settle heap stack at)
          (enter heap stack frame e (get node :dst) at))
        nil)
      (terminate heap stack frame (get block :term) at)))

  (defn leek [unit & args]
    "Run the entry function of UNIT on ARGS: its :result, and the :verdicts the run gives."
    (def heap (make-heap))
    (def stack @[(make-frame heap (functions unit) (get unit 0) args nil nil)])
    (def @outcome nil)
    (while (nil? outcome) (assign outcome (tick heap stack)))
    {:result (get outcome 1) :verdicts (freeze (get heap :verdicts))})

  {:leek leek})
