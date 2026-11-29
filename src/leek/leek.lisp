(elle/epoch 19)
# audited: 2026-11-29
# Leek: run a unit's entry function on regions held as data, a step at a time over a stack of frames, and answer its result and verdicts.
# src/leek/overview.md

(fn []
  (def {:make-heap make-heap} ((import "./heap")))
  (def {:sweep sweep} ((import "./reach")))
  (def {:functions functions :make-frame make-frame :roots roots :settle settle}
    ((import "./frames")))
  (def {:run run} ((import "./kinds")))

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
    "Push the frame the effect E enters, which returns into the register DST of
     FRAME. A tail call ends FRAME first, and the new frame returns where FRAME
     would have."
    (def back (if (get e :tail) (get (pop stack) :dst) dst))
    (push stack
          (make-frame heap (get frame :funs) (get e :fun) (get e :args)
                      (get e :closure) back))
    (when (get e :tail) (sweep heap (roots stack) at))
    nil)

  (defn tick [heap stack]
    "Run the next step of the frame on top of STACK: [:done v] where the run ends, or nil."
    (def frame (last stack))
    (def block (get (get frame :blocks) (get frame :label)))
    (def i (get frame :i))
    (def at
      [(get (get frame :fun) :id)
       (+ (get (get frame :starts) (get frame :label)) i)])
    (def term? (>= i (length (get block :instrs))))
    (def node (if term? (get block :term) (get (get block :instrs) i)))
    (put frame :i (+ i 1))
    (def e (run frame node at term?))
    (if (nil? e)
      (begin
        (settle heap stack at)
        nil)
      (match (get e :effect)
        :enter (enter heap stack frame e (get node :dst) at)
        :return (finish heap stack (get e :value) at))))

  (defn leek [unit & args]
    "Run the entry function of UNIT on ARGS: its :result, and the :verdicts the run gives."
    (def heap (make-heap))
    (def stack @[(make-frame heap (functions unit) (get unit 0) args nil nil)])
    (def @outcome nil)
    (while (nil? outcome) (assign outcome (tick heap stack)))
    {:result (get outcome 1) :verdicts (freeze (get heap :verdicts))})

  {:leek leek})
