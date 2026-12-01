(elle/epoch 20)
# audited: 2026-11-30
# Leek: run a unit's entry function on regions held as data, a step at a time over the stack of each fiber, and answer what the run gave.
# src/leek/overview.md

(fn [&opt natives]
  (def {:make-heap make-heap
        :regions-of regions-of
        :region-at region-at
        :items-of items-of
        :store store} ((import "./heap")))
  (def {:sweep sweep} ((import "./reach")))
  (def {:functions functions :make-frame make-frame :roots roots :settle settle}
    ((import "./frames")))
  (def {:step step :run run} ((import "./kinds") natives))

  # STACKS holds the first fiber's stack under :first, and the stack of each
  # other fiber under the number of its fiber value's region. The heap holds
  # no stack, because each frame holds closures over the heap.

  (defn stack-of [stacks n]
    "The stack of the fiber whose fiber value is the region N, or of the first
     fiber where N is nil."
    (get stacks (if (nil? n) :first n)))

  (defn held-of [stacks]
    "A function from the number of a fiber value's region to the roots of its
     fiber's stack."
    (fn [n] (roots (get stacks n []))))

  (defn swept [heap stacks at]
    "Sweep at AT from the first fiber's stack."
    (sweep heap (roots (get stacks :first)) at (held-of stacks)))

  (defn payload [heap n v]
    "Write V over the payload of the fiber value that is the region N."
    (store heap [:heap n] [(get (items-of heap [:heap n]) 0) v]))

  (defn back [heap stacks fiber v]
    "Run on the fiber that resumed FIBER, the region of a fiber value, and
     write V into the register of the Call that resumed it."
    (put heap :running (get fiber :parent))
    ((get (last (stack-of stacks (get fiber :parent))) :write) (get fiber :dst)
      v))

  (defn finish [heap stacks v at]
    "End the running fiber's top frame with the value V at AT: [:done v] for
     the last frame of the first fiber, or nil once V is written. The last
     frame of another fiber writes V over its payload and ends that fiber."
    (def n (get heap :running))
    (def stack (stack-of stacks n))
    (def frame (pop stack))
    (cond
      (not (empty? stack))
        (begin
          ((get (last stack) :write) (get frame :dst) v)
          (swept heap stacks at)
          nil)
      (nil? n)
        (begin
          (sweep heap [v] at (held-of stacks))
          [:done v])
      true
        (let [fiber (region-at heap n)]
          (payload heap n v)
          (put fiber :status :dead)
          (back heap stacks fiber v)
          (swept heap stacks at)
          nil)))

  (defn enter [heap stacks frame e dst at]
    "Push the frame the effect E enters, which returns into the register DST of
     FRAME. A tail call ends FRAME first, and the new frame returns where FRAME
     would have."
    (def stack (stack-of stacks (get heap :running)))
    (def dst-of (if (get e :tail) (get (pop stack) :dst) dst))
    (push stack
          (make-frame heap (get frame :funs) (get e :fun) (get e :args)
                      (get e :closure) dst-of))
    (when (get e :tail) (swept heap stacks at))
    nil)

  (defn resume [heap stacks frame e dst at]
    "Run the fiber of the effect E's fiber value, which writes into the
     register DST of FRAME when it parks or ends. A new fiber starts at its
     body's frame, and a parked one takes the effect's value where it parked."
    (def n (get (get e :fiber) 1))
    (def fiber (region-at heap n))
    (if (= :new (get fiber :status))
      (put stacks n
           @[(make-frame heap (get frame :funs) (get e :fun) (get e :args)
                         (get e :closure) nil)])
      (unless (nil? (get fiber :param))
        ((get (last (get stacks n)) :write) (get fiber :param) (get e :value))))
    (put fiber :status :alive)
    (put fiber :parent (get heap :running))
    (put fiber :dst dst)
    (put heap :running n)
    (settle heap (get stacks :first) at (held-of stacks))
    nil)

  (defn park [heap stacks e at]
    "Park the running fiber with the effect E's value as its payload, and run
     its parent on: nil, or [:signal s v] where the first fiber emits, which
     ends the run. An Emit parks at E's block, and a raise, which names no
     block, after its step, where a resume writes into E's :dst."
    (def n (get heap :running))
    (if (nil? n)
      [:signal (get e :signal) (get e :value)]
      (let [fiber (region-at heap n)
            top (last (get stacks n))
            label (get e :label)]
        (payload heap n (get e :value))
        (put fiber :status :paused)
        (if (nil? label)
          (put fiber :param (get e :dst))
          (let [params (get (get (get top :blocks) label) :params [])]
            (put fiber :param (unless (empty? params) (get params 0)))
            (put top :label label)
            (put top :i 0)))
        (back heap stacks fiber (get e :value))
        (settle heap (get stacks :first) at (held-of stacks))
        nil)))

  (defn tick [heap stacks spent?]
    "Run the next step of the running fiber's top frame, or stop at it where
     the run is SPENT?: [:done v] or [:signal s v] where the run ends, or nil."
    (def frame (last (stack-of stacks (get heap :running))))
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
        (settle heap (get stacks :first) at (held-of stacks))
        nil)
      (match (get e :effect)
        :enter (enter heap stacks frame e (get node :dst) at)
        :return (finish heap stacks (get e :value) at)
        :resume (resume heap stacks frame e (get node :dst) at)
        :emit (park heap stacks e at))))

  (defn leek [unit &opt args &named fuel]
    "Run the entry function of UNIT on the array ARGS, for at most FUEL steps:
     its :result, or the :signal and :payload of an Emit of the first fiber,
     the :verdicts the run gives, and the :regions it made."
    (def given (if (nil? args) [] args))
    (unless (array? given)
      (error {:error :leek
              :reason :bad-arguments
              :message "leek: the arguments are one array"}))
    (def heap (make-heap))
    (def stacks
      @{:first @[(make-frame heap (functions unit) (get unit 0) given nil nil)]})
    (def @outcome nil)
    (def @steps 0)
    (while (nil? outcome)
      (assign outcome (tick heap stacks (and (not (nil? fuel)) (>= steps fuel))))
      (assign steps (+ steps 1)))
    (def told
      {:verdicts (freeze (get heap :verdicts)) :regions (regions-of heap)})
    (match outcome
      [:done v] (put told :result v)
      [:signal signal v] (merge told {:signal signal :payload v})))

  {:leek leek})
