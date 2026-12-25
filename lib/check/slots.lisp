(elle/epoch 22)
; audited: 2026-12-24
;; The slots of the phase of pairs: each draw that has edges, those edges, and a number for each of them.
;; docs/stdlib/check/pairs.md
;; docs/stdlib/check/overview.md
;;
;; A slot is a struct: how many draws came before its draw, as `:at`, its
;; `:edges`, which are choices, and as `:base` the number of its first edge.
;; The numbers of its edges count up from that base, and no other slot of the
;; table has them. The phase names an edge by its number.

(fn []
  (def few 8)

  (defn edges-of [n bias]
    "The choices the phase gives a draw of bound N and BIAS."
    (let [named (cond
                  (array? bias) bias
                  (and (struct? bias) (has? bias :number)) (get bias :number)
                  true nil)]
      (cond
        (and named (not (empty? named)))
          (sort (distinct (concat [0] named)))
        (= bias :length)
          (->array (range (min n 3)))
        (<= n few) (->array (range n))
        true [])))

  (defn table []
    "An empty table of slots, as a struct of functions."
    (def slots @{})
    (def slot-of @[])
    (def choice-of @[])

    (defn slot-at [at n bias]
      "The slot of the draw of bound N and BIAS that AT draws came before, or
       nil when it has fewer than 2 edges."
      (let [key [at n bias]]
        (unless (has? slots key)
          (let [edges (edges-of n bias)]
            (put slots key
                 (when (> (length edges) 1)
                   {:at at :base (length slot-of) :edges edges}))
            (when-let [slot (get slots key)]
              (each c in edges
                (push slot-of slot)
                (push choice-of c)))))
        (get slots key)))

    (defn numbers [slot]
      "The number of each edge of SLOT."
      (range (slot :base) (+ (slot :base) (length (slot :edges)))))

    {:slot-at slot-at
     :numbers numbers
     :slot (fn [e] (get slot-of e))
     :choice (fn [e] (get choice-of e))})

  (defn same? [p q]
    "Whether P and Q are one slot of a table."
    (= (p :base) (q :base)))

  {:table table :same? same?})
