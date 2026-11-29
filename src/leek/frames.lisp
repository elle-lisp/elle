(elle/epoch 19)
# audited: 2026-11-29
# Leek's frames: a run of one function, its registers and its closure, its jump to a block, and the roots a stack of them holds.
# src/leek/overview.md

(fn []
  (def {:pointer? pointer?} ((import "./heap")))
  (def {:check-read check-read :sweep sweep} ((import "./reach")))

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

  (defn functions [unit]
    "Each function of UNIT but the entry function, by its :id."
    (def funs @{})
    (each f in (rest unit)
      (put funs (get f :id) f))
    funs)

  (defn make-frame [heap funs fun args closure dst]
    "A frame that runs FUN on ARGS, over HEAP and the functions FUNS. CLOSURE is
     the closure it runs or nil, and DST the register of the frame below that
     its Return writes. A write over a pointer marks the frame, so the run sweeps
     after the step."
    (def [blocks starts] (layout fun))
    (def regs @{})
    (def frame
      @{:heap heap
        :funs funs
        :fun fun
        :blocks blocks
        :starts starts
        :args args
        :closure closure
        :dst dst
        :regs regs
        :label (get fun :entry)
        :i 0
        :dirty false})
    (put frame :peek (fn [r] (get regs r)))
    (put frame
         :read (fn [r at]
                 (def v (get regs r))
                 (check-read heap r v at)
                 v))
    (put frame
         :write (fn [r v]
                  (when (pointer? (get regs r)) (put frame :dirty true))
                  (put regs r v)
                  nil))
    frame)

  (defn hand [frame label args]
    "Write the values of the registers ARGS into the parameters of the block
     LABEL of FRAME, at once, and make that block's start the next step."
    (def vs (->array (map (get frame :peek) args)))
    (def params (get (get (get frame :blocks) label) :params []))
    (each i in (range (length params))
      ((get frame :write) (get params i) (get vs i)))
    (put frame :label label)
    (put frame :i 0)
    nil)

  (defn roots [stack]
    "The values the frames of STACK hold: each register, and each frame's closure."
    (mapcat (fn [f] [(get f :closure) ;(values (get f :regs))]) stack))

  (defn settle [heap stack at]
    "Sweep at AT where a step of the frame on top of STACK wrote over a pointer."
    (def frame (last stack))
    (when (get frame :dirty)
      (put frame :dirty false)
      (sweep heap (roots stack) at)))

  {:functions functions
   :layout layout
   :make-frame make-frame
   :hand hand
   :roots roots
   :settle settle})
