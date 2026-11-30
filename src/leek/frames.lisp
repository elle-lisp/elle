(elle/epoch 19)
# audited: 2026-11-29
# Leek's frames: a run of one function, its registers and its closure, its jump to a block, and the roots a stack of them holds.
# src/leek/overview.md

(fn []
  (def {:pointer? pointer? :let-go let-go} ((import "./heap")))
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
     its Return writes. A write over a pointer lets go of it, so the run sweeps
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
        :i 0})
    (put frame :peek (fn [r] (get regs r)))
    (put frame
         :read (fn [r at]
                 (def v (get regs r))
                 (check-read heap r v at)
                 v))
    (put frame
         :write (fn [r v]
                  (when (pointer? (get regs r)) (let-go heap))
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

  (defn settle [heap stack at held]
    "Sweep at AT, with the roots of STACK and the stacks HELD answers, where a
     step let go of a pointer."
    (when (get heap :let-go) (sweep heap (roots stack) at held)))

  {:functions functions
   :layout layout
   :make-frame make-frame
   :hand hand
   :roots roots
   :settle settle})
