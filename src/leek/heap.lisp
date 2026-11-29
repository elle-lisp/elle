(elle/epoch 19)
# audited: 2026-11-29
# Leek's regions: making one per allocation, the Move that changes its owner, freeing it with what it owns, and what a value reaches.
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

  (defn alloc [heap shape items at]
    "A pointer to a new region made at AT, holding the value of SHAPE over
     ITEMS. The fiber owns the region, and the region owns nothing."
    (def regions (get heap :regions))
    (push regions
          @{:shape shape
            :items (freeze items)
            :made at
            :owner nil
            :freed nil
            :reported false})
    [:heap (- (length regions) 1)])

  (defn alloc-closure [heap id captures at]
    "A pointer to a new region made at AT, holding a closure of the function ID
     over CAPTURES, which it borrows."
    (def v (alloc heap :closure captures at))
    (put (region-at heap (get v 1)) :function id)
    v)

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
    "Make ITEMS the items of the region V points to. No owner changes."
    (put (region-at heap (get v 1)) :items (freeze items)))

  (defn holds? [heap n v]
    "Whether the value of the region N holds the pointer V among its items."
    (any? (fn [x] (and (pointer? x) (= (get x 1) (get v 1))))
          (get (region-at heap n) :items)))

  (defn move-into [heap v c]
    "Run a Move of V into the container C, and answer whether the moves
     document accepts it. A Move of an immediate changes nothing."
    (def r (when (pointer? v) (region-at heap (get v 1))))
    (cond
      (nil? r) true
      (not (nil? (get r :owner))) false
      (not (pointer? c)) false
      (owned-by? heap (get c 1) (get v 1)) false
      true
        (begin
          (put r :owner (get c 1))
          true)))

  (defn move-out [heap v]
    "Run a Move of V to the fiber, and answer whether the moves document
     accepts it. A Move of an immediate, or of a value the fiber owns, changes
     nothing."
    (def r (when (pointer? v) (region-at heap (get v 1))))
    (def o (when r (get r :owner)))
    (cond
      (nil? o) true
      (holds? heap o v) false
      true
        (begin
          (put r :owner nil)
          true)))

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
   :move-into move-into
   :move-out move-out
   :free free
   :check-read check-read
   :sweep sweep})
