(elle/epoch 20)
# audited: 2026-11-30
# The copy of a value in leek: the host value that a native or an operation reads in its place, one for each region the value reaches.
# src/leek/natives.md

(fn []
  (def {:pointer? pointer?
        :host-of host-of
        :shape-of shape-of
        :items-of items-of} ((import "./heap")))

  (defn duplicate [h]
    "A new host value equal to the leaf H, and as mutable as H."
    (if (mutable? h) (thaw (freeze h)) (freeze (thaw h))))

  (defn hosting [heap copies stop]
    "A function from a value to the host value that stands for it: the value
     itself where it is an immediate, or the one copy of the region it points
     to. COPIES holds each copy by the number of its region. STOP stops leek
     with a reason, at a closure or a cell, which have no copy."
    (defn keep [n c]
      "Record C as the copy of the region N, and answer C."
      (put copies n c)
      c)
    (defn host [v]
      "The host value that stands for V. The copy of a mutable array, struct
       or set is recorded before its items are copied, so a cycle ends."
      (def n (when (pointer? v) (get v 1)))
      (cond
        (closure? v) (stop :no-rule)
        (nil? n) v
        (has? copies n) (get copies n)
        true
          (let [items (items-of heap v)]
            (match (shape-of heap v)
              :leaf
                (keep n (duplicate (host-of heap v)))
              :array
                (keep n (apply array (->array (map host items))))
              :set
                (keep n (apply set (->array (map host items))))
              :set-mut
                (let [c (keep n @||)]
                  (each x in items
                    (put c (host x)))
                  c)
              :pair
                (keep n (pair (host (get items 0)) (host (get items 1))))
              :struct
                (keep n (apply struct (->array (map host items))))
              :array-mut
                (let [c (keep n @[])]
                  (each x in items
                    (push c (host x)))
                  c)
              :struct-mut
                (let [c (keep n @{})]
                  (each i in (range (/ (length items) 2))
                    (put c (host (get items (* 2 i)))
                         (host (get items (+ 1 (* 2 i))))))
                  c)
              _ (stop :no-rule)))))
    host)

  {:hosting hosting})
