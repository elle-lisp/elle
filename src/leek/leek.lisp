(elle/epoch 19)
# audited: 2026-11-29
# Leek: run a unit's entry function on regions held as data, a step at a time over a stack of frames, and answer what the run gave.
# src/leek/overview.md

(fn []
  (def {:make-heap make-heap :regions-of regions-of} ((import "./heap")))
  (def {:sweep sweep} ((import "./reach")))
  (def {:functions functions :make-frame make-frame :roots roots :settle settle}
    ((import "./frames")))
  (def {:step step :run run} ((import "./kinds")))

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

  (defn tick [heap stack spent?]
    "Run the next step of the frame on top of STACK, or stop at it where the
     run is SPENT?: [:done v] where the run ends, or nil."
    (def frame (last stack))
    (def block (get (get frame :blocks) (get frame :label)))
    (def i (get frame :i))
    (def at
      [(get (get frame :fun) :id)
       (+ (get (get frame :starts) (get frame :label)) i)])
    (def term? (>= i (length (get block :instrs))))
    (def node (if term? (get block :term) (get (get block :instrs) i)))
    (def s (step frame node at))
    (when spent? ((get s :stop) :fuel))
    (put frame :i (+ i 1))
    (def e (run s term?))
    (if (nil? e)
      (begin
        (settle heap stack at)
        nil)
      (match (get e :effect)
        :enter (enter heap stack frame e (get node :dst) at)
        :return (finish heap stack (get e :value) at))))

  (defn leek [unit &opt args &named fuel]
    "Run the entry function of UNIT on the array ARGS, for at most FUEL steps:
     its :result, the :verdicts the run gives, and the :regions it made."
    (def given (if (nil? args) [] args))
    (unless (array? given)
      (error {:error :leek
              :reason :bad-arguments
              :message "leek: the arguments are one array"}))
    (def heap (make-heap))
    (def stack @[(make-frame heap (functions unit) (get unit 0) given nil nil)])
    (def @outcome nil)
    (def @steps 0)
    (while (nil? outcome)
      (assign outcome (tick heap stack (and (not (nil? fuel)) (>= steps fuel))))
      (assign steps (+ steps 1)))
    {:result (get outcome 1)
     :verdicts (freeze (get heap :verdicts))
     :regions (regions-of heap)})

  {:leek leek})
