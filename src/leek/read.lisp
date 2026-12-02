(elle/epoch 22)
; audited: 2026-12-02
; Leek's rule of each kind that reads an argument of its frame, a capture of its closure, an item of a region, or a scrutinee.
; src/leek/rules.md

(fn []
  (def {:shape-of shape-of :items-of items-of} ((import "./heap")))
  (def {:check-held check-held} ((import "./reach")))

  (defn closure-of [s]
    "The closure the frame of the step S runs; a frame with none has no capture and no self."
    (def k (get s:frame :closure))
    (when (nil? k) (s:stop :no-rule))
    k)

  (defn param [s]
    "Write the argument of the frame at the step S's :index."
    (s:write (get (get s:frame :args) (get s:node :index))))

  (defn load-capture-raw [s]
    "Write the capture at the step S's :index, read out of the frame's closure.
     An index past the capture count names a local slot, which has no rule."
    (def k (closure-of s))
    (def i (get s:node :index))
    (unless (int? i) (s:stop :bad-operand))
    (unless (< i (length (get (get s:frame :fun) :captures))) (s:stop :no-rule))
    (check-held s:heap k s:at)
    (s:write (get (items-of s:heap k) i)))

  (defn item [field shapes i]
    "A rule that writes the item at I of the value the step's FIELD points to,
     which has to be of a shape in SHAPES."
    (fn [s] (s:write (get (items-of s:heap (s:shaped field shapes)) i))))

  (defn held [shapes at absent raises?]
    "A rule that reads the step's :src, and writes its item at AT, or at the
     step's :index where AT is nil. The value has to be of a shape in SHAPES
     and hold that item. For any other value the rule writes ABSENT, or
     raises where RAISES?. A cell is no value a unit reads this way."
    (fn [s]
      (def v (s:use :src))
      (def shape (shape-of s:heap v))
      (when (= :cell shape) (s:stop :bad-operand))
      (def i (if (nil? at) (get s:node :index) at))
      (unless (int? i) (s:stop :bad-operand))
      (def items (if (has? shapes shape) (items-of s:heap v) []))
      (cond
        (< i (length items)) (s:write (get items i))
        raises? (s:raise)
        true (s:write absent))))

  {:param param
   :load-capture-raw load-capture-raw
   :load-self (fn [s] (s:write (closure-of s)))
   :first (item :pair |:pair| 0)
   :rest (item :pair |:pair| 1)
   :load-capture-cell (item :cell |:cell| 0)
   :first-or-nil (held |:pair| 0 nil false)
   :rest-or-nil (held |:pair| 1 () false)
   :array-mut-ref-or-nil (held |:array :array-mut| nil nil false)
   :first-destructure (held |:pair| 0 nil true)
   :rest-destructure (held |:pair| 1 nil true)
   :array-mut-ref-destructure (held |:array :array-mut| nil nil true)
   :syntax-view (fn [s] (s:write (s:use :src)))
   :match-fail (fn [s]
                 (s:use :src)
                 (s:raise))})
