(elle/epoch 19)
# audited: 2026-11-29
# Leek's rule of each kind that reads an argument of its frame, a capture of its closure, an element of a pair, or the value of a cell.
# src/leek/overview.md

(fn []
  (def {:items-of items-of} ((import "./heap")))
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
    (unless (< i (length (get (get s:frame :fun) :captures))) (s:stop :no-rule))
    (check-held s:heap k s:at)
    (s:write (get (items-of s:heap k) i)))

  (defn item [field shapes i]
    "A rule that writes the item at I of the value the step's FIELD points to,
     which has to be of a shape in SHAPES."
    (fn [s] (s:write (get (items-of s:heap (s:shaped field shapes)) i))))

  {:param param
   :load-capture-raw load-capture-raw
   :load-self (fn [s] (s:write (closure-of s)))
   :first (item :pair |:pair| 0)
   :rest (item :pair |:pair| 1)
   :load-capture-cell (item :cell |:cell| 0)})
