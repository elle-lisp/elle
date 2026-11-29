(elle/epoch 19)
# audited: 2026-11-29
# Leek's regions: making one per allocation, its owner, freeing it with what it owns, and what a value reaches.
# src/leek/overview.md

(fn []
  (defn make-heap []
    "An empty heap: no region yet, and no verdict."
    @{:regions @[] :verdicts @[]})

  (defn pointer? [v]
    "Whether V is a pointer, [:heap n], and not an immediate."
    (and (array? v) (= :heap (get v 0))))

  (defn region-at [heap n]
    "The region numbered N."
    (get (get heap :regions) n))

  (defn shape-of [heap v]
    "The shape of the value V points to, :array, :array-mut, :pair or
     :closure, or nil for an immediate."
    (when (pointer? v)
      (get (region-at heap (get v 1)) :shape)))

  (defn items-of [heap v]
    "The elements of the array, the head and the tail of the pair, or the
     captures of the closure, that V points to."
    (get (region-at heap (get v 1)) :items))

  (defn note [heap verdict]
    "Add VERDICT to the verdicts HEAP holds, in the order the run meets them."
    (push (get heap :verdicts) verdict))

  (defn owned-by? [heap r n]
    "Whether the chain of owners of the region R reaches the region N."
    (cond
      (= r n) true
      (nil? (get (region-at heap r) :owner)) false
      true
        (owned-by? heap (get (region-at heap r) :owner) n)))

  (defn adopt [heap n items]
    "Make the region N the owner of each region of ITEMS the fiber owns, but
     one on N's own chain of owners, which would close a cycle."
    (each v in (filter pointer? items)
      (let [m (get v 1)
            r (region-at heap m)]
        (when (and (nil? (get r :owner)) (nil? (get r :freed))
                   (not (owned-by? heap n m)))
          (put r :owner n)))))

  (defn make-region [heap shape items at]
    "The number of a new region made at AT, holding the value of SHAPE over ITEMS, owning nothing."
    (def regions (get heap :regions))
    (push regions
          @{:shape shape
            :items (freeze items)
            :made at
            :owner nil
            :freed nil
            :reported false})
    (- (length regions) 1))

  (defn alloc [heap shape items at]
    "A pointer to a new region made at AT, holding the value of SHAPE over ITEMS.
     The region owns each operand's region the fiber owns."
    (def n (make-region heap shape items at))
    (adopt heap n items)
    [:heap n])

  (defn alloc-closure [heap id captures takes at]
    "A pointer to a new region made at AT, holding a closure of the function ID
     over CAPTURES. The region owns each capture at a position of TAKES the fiber owns."
    (def n (make-region heap :closure captures at))
    (put (region-at heap n) :function id)
    (adopt heap n (map (fn [i] (get captures i)) takes))
    [:heap n])

  (defn function-of [heap v]
    "The function :id of the closure V points to."
    (get (region-at heap (get v 1)) :function))

  (defn check-held [heap v at]
    "Give :stale at AT, with no register, where the region V points to is freed."
    (def region (region-at heap (get v 1)))
    (when (get region :freed)
      (note heap
            {:verdict :stale
             :at at
             :reg nil
             :region (get v 1)
             :freed (get region :freed)})))

  (defn store [heap v items]
    "Make ITEMS the items of the region V points to, which then owns each of
     their regions the fiber owns."
    (put (region-at heap (get v 1)) :items (freeze items))
    (adopt heap (get v 1) items))

  (defn free [heap v at]
    "Free at AT the region V points to, and every region it owns; :twice for one freed before."
    (when (pointer? v)
      (each r in (filter (fn [r] (owned-by? heap r (get v 1)))
                         (range (length (get heap :regions))))
        (let [region (region-at heap r)]
          (if (get region :freed)
            (note heap
                  {:verdict :twice :at at :region r :freed (get region :freed)})
            (put region :freed at))))))

  (defn reach [heap roots]
    "The regions ROOTS reach, in the order a walk meets them. A freed region
     reaches no further."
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
                (push todo item)))))))
    order)

  (defn check-read [heap r v at]
    "Give :stale at AT where V, the value of the register R, reaches a freed
     region: the first such region a walk meets."
    (def freed
      (filter (fn [n] (get (region-at heap n) :freed)) (reach heap [v])))
    (unless (empty? freed)
      (let [n (first freed)]
        (note heap
              {:verdict :stale
               :at at
               :reg r
               :region n
               :freed (get (region-at heap n) :freed)}))))

  (defn sweep [heap roots at]
    "Give :unreached at AT, once, for each region neither freed nor reached from ROOTS."
    (def reached @{})
    (each n in (reach heap roots)
      (put reached n true))
    (each n in (range (length (get heap :regions)))
      (let [region (region-at heap n)]
        (unless (or (get region :freed) (get region :reported) (has? reached n))
          (put region :reported true)
          (note heap
                {:verdict :unreached :at at :region n :made (get region :made)})))))

  {:make-heap make-heap
   :pointer? pointer?
   :shape-of shape-of
   :items-of items-of
   :alloc alloc
   :alloc-closure alloc-closure
   :function-of function-of
   :check-held check-held
   :store store
   :free free
   :check-read check-read
   :sweep sweep})
