(elle/epoch 20)
# audited: 2026-11-30
# Leek's two invariants: what a value reaches, the check of a read, and the sweep for a region that nothing reaches.
# src/leek/overview.md

(fn []
  (def {:pointer? pointer? :region-at region-at :note note :outside? outside?}
    ((import "./heap")))

  (defn reach [heap roots &opt held]
    "The regions ROOTS reach, in the order a walk meets them. A freed region
     reaches no further. Where HELD is given, a fiber value also reaches what
     HELD answers for its number: the roots of its fiber's stack."
    (def seen @{})
    (def order @[])
    (def todo @[])
    (each v in roots
      (push todo v))
    (def @i 0)
    (while (< i (length todo))
      (let [v (get todo i)]
        (assign i (+ i 1))
        (when (and (pointer? v) (not (has? seen (get v 1))))
          (let [n (get v 1)]
            (put seen n true)
            (push order n)
            (unless (get (region-at heap n) :freed)
              (each item in (get (region-at heap n) :items)
                (push todo item))
              (when (and held (= :fiber (get (region-at heap n) :shape)))
                (each item in (held n)
                  (push todo item))))))))
    order)

  (defn stale [heap at reg n]
    "Give :stale at AT for the freed region N, which the register REG reaches;
     REG is nil for a capture."
    (note heap
          {:verdict :stale
           :at at
           :reg reg
           :region n
           :freed (get (region-at heap n) :freed)}))

  (defn check-held [heap v at]
    "Give :stale at AT, with no register, where the region V points to is freed."
    (when (get (region-at heap (get v 1)) :freed) (stale heap at nil (get v 1))))

  (defn check-read [heap r v at]
    "Give :stale at AT where V, the value of the register R, reaches a freed
     region: the first such region a walk meets."
    (def freed
      (filter (fn [n] (get (region-at heap n) :freed)) (reach heap [v])))
    (unless (empty? freed) (stale heap at r (first freed))))

  (defn sweep [heap roots at held]
    "Give :unreached at AT, once, for each region neither freed nor reached
     from ROOTS, but for a region the outside owns. HELD answers the roots of
     the stack of a fiber value's fiber, by its number. The sweep answers for
     each pointer a step let go of before it."
    (put heap :let-go false)
    (def reached @{})
    (each n in (reach heap roots held)
      (put reached n true))
    (each n in (range (length (get heap :regions)))
      (let [region (region-at heap n)]
        (unless (or (get region :freed) (get region :reported) (has? reached n)
                    (outside? heap n))
          (put region :reported true)
          (note heap
                {:verdict :unreached :at at :region n :made (get region :made)})))))

  {:check-held check-held :check-read check-read :sweep sweep})
