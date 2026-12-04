(elle/epoch 22)
; audited: 2026-12-02
; Leek's rules of the kinds that change who owns or holds a value: Move, Release, Pop and StoreCaptureCell.
; src/leek/rules.md

(fn []
  (def {:pointer? pointer?
        :items-of items-of
        :outside? outside?
        :store store
        :move-into move-into
        :move-out move-out
        :free free} ((import "./heap")))

  (defn move [s]
    "Run the Move of the step S: its value, then its container where it names one."
    (def v (s:use :value))
    (unless (if (has? s:node :into)
              (move-into s:heap v (s:use :into))
              (move-out s:heap v))
      (s:stop :bad-operand)))

  (defn release [s]
    "Free what the step S's :value points to. A Release gives no use, so the
     read checks nothing. No step frees a region the outside owns."
    (def v ((get s:frame :peek) (get s:node :value)))
    (when (and (pointer? v) (outside? s:heap (get v 1))) (s:stop :bad-operand))
    (free s:heap v s:at)
    nil)

  (defn pop-last [s]
    "Take the last element out of the mutable array the step S's :src points
     to, and write it. No owner changes, and an empty array raises."
    (def m (s:shaped :src |:array-mut|))
    (def xs (items-of s:heap m))
    (when (empty? xs) (s:raise))
    (store s:heap m (slice xs 0 (- (length xs) 1)))
    (s:write (last xs)))

  (defn store-cell [s]
    "Write the step S's :value over the value of the cell its :cell points to,
     and the old value into its :out where it names one. The old value keeps
     its owner."
    (let [c (s:shaped :cell |:cell|)
          v (s:use :value)
          old (get (items-of s:heap c) 0)]
      (store s:heap c [v])
      (when (has? s:node :out) ((get s:frame :write) (get s:node :out) old))
      nil))

  {:move move :release release :pop pop-last :store-capture-cell store-cell})
