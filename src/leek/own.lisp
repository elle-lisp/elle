(elle/epoch 22)
; audited: 2026-12-14
; Leek's rules of the kinds that change who owns or holds a value: Move, Release, Pop and StoreCaptureCell.
; src/leek/rules.md
; src/leek/overview.md

(fn []
  (def {:pointer? pointer?
        :region-at region-at
        :items-of items-of
        :outside? outside?
        :among? among?
        :store store
        :free free} ((import "./heap")))

  (defn owned-by? [heap r n]
    "Whether the chain of owners of the region R reaches the region N. The
     chain ends at the fiber or at the outside."
    (cond
      (= r n) true
      (nil? (get (region-at heap r) :owner)) false
      (outside? heap r) false
      true
        (owned-by? heap (get (region-at heap r) :owner) n)))

  (defn holds? [heap n v]
    "Whether the value of the region N holds the pointer V among its items."
    (among? (get (region-at heap n) :items) v))

  (defn move-into [heap v c]
    "Run a Move of V into the container C, and answer whether the moves
     document accepts it. A Move of an immediate changes nothing."
    (def r (when (pointer? v) (region-at heap (get v 1))))
    (cond
      (nil? r) true
      (not (= (get heap :running) (get r :owner))) false
      (not (pointer? c)) false
      (owned-by? heap (get c 1) (get v 1)) false
      true
        (begin
          (put r :owner (get c 1))
          true)))

  (defn fiber? [heap o]
    "Whether the owner O is a fiber: nil for the first, or a fiber value's region."
    (or (nil? o) (and (number? o) (= :fiber (get (region-at heap o) :shape)))))

  (defn move-out [heap v]
    "Run a Move of V to the running fiber, and answer whether leek accepts it.
     A Move of an immediate, or of a value that fiber owns, changes nothing.
     The fiber takes no value from the outside or from the first fiber. From
     a fiber value it takes the payload, which the Move writes nil over, or a
     value the fiber value owns and no longer holds."
    (def r (when (pointer? v) (region-at heap (get v 1))))
    (def o (when r (get r :owner)))
    (defn take []
      (put r :owner (get heap :running))
      true)
    (cond
      (nil? r) true
      (= (get heap :running) o) true
      (= :outside o) false
      (nil? o) false
      (and (fiber? heap o) (among? [(get (items-of heap [:heap o]) 1)] v))
        (begin
          (store heap [:heap o] [(get (items-of heap [:heap o]) 0) nil])
          (take))
      (holds? heap o v) false
      true (take)))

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
