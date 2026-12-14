(elle/epoch 22)
; audited: 2026-12-14
; Leek's regions: making one per allocation or constant, the Move that changes its owner, and freeing it with what it owns.
; src/leek/overview.md

(fn []
  (defn make-heap []
    "An empty heap: no region yet, no verdict, no pointer let go of, and the
     first fiber running. :running is the number of the running fiber's fiber
     value, or nil for the first fiber."
    @{:regions @[] :verdicts @[] :let-go false :running nil})

  (defn pointer? [v]
    "Whether V is a pointer, [:heap n], and not an immediate."
    (and (array? v) (= :heap (get v 0))))

  (defn inline? [x]
    "Whether X is an inline string: a string with no identity, so that a copy
     of it is X itself."
    (and (string? x) (not (mutable? x)) (%identical? x (freeze (thaw x)))))

  (defn immediate? [x]
    "Whether X is an immediate: no heap value of the subject's. An inline
     string is one."
    (or (nil? x) (= () x) (boolean? x) (number? x) (symbol? x) (keyword? x)
        (native-fn? x) (inline? x)))

  (defn region-at [heap n]
    "The region numbered N."
    (get (get heap :regions) n))

  (defn shape-of [heap v]
    "The shape of the value V points to, :array, :array-mut, :pair, :struct,
     :struct-mut, :set, :set-mut, :closure, :cell, :fiber or :leaf, or nil for
     an immediate."
    (when (pointer? v)
      (get (region-at heap (get v 1)) :shape)))

  (defn items-of [heap v]
    "The elements of the array or the set, the head and the tail of the pair,
     each key then its value of the struct, mutable or not, the captures of the
     closure, or the one value of the cell, that V points to. A leaf has none."
    (get (region-at heap (get v 1)) :items))

  (defn note [heap verdict]
    "Add VERDICT to the verdicts HEAP holds, in the order the run meets them."
    (push (get heap :verdicts) verdict))

  (defn outside? [heap n]
    "Whether the outside owns the region N."
    (= :outside (get (region-at heap n) :owner)))

  (defn owned-by? [heap r n]
    "Whether the chain of owners of the region R reaches the region N. The
     chain ends at the fiber or at the outside."
    (cond
      (= r n) true
      (nil? (get (region-at heap r) :owner)) false
      (outside? heap r) false
      true
        (owned-by? heap (get (region-at heap r) :owner) n)))

  (defn constant-of [heap host]
    "The pointer to the region of the constant HOST, or nil before its first
     load. Two constants may hold equal values, so identity names one."
    (def n
      (find (fn [n] (%identical? host (get (region-at heap n) :constant)))
            (range (length (get heap :regions)))))
    (unless (nil? n) [:heap n]))

  (defn give-outside [heap host v]
    "Give the region V points to to the outside, as the region of the
     constant HOST, and answer V."
    (def region (region-at heap (get v 1)))
    (put region :owner :outside)
    (put region :constant host)
    v)

  (defn alloc [heap shape items at]
    "A pointer to a new region made at AT, holding the value of SHAPE over
     ITEMS. The running fiber owns the region, and the region owns nothing."
    (def regions (get heap :regions))
    (push regions
          @{:shape shape
            :items (freeze items)
            :made at
            :owner (get heap :running)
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

  (defn alloc-leaf [heap host at]
    "A pointer to a new region made at AT, holding the leaf HOST: a host value
     that holds no heap value, and that no other region holds."
    (def v (alloc heap :leaf [] at))
    (put (region-at heap (get v 1)) :host host)
    v)

  (defn host-of [heap v]
    "The host value of the leaf V points to."
    (get (region-at heap (get v 1)) :host))

  (defn store-leaf [heap v host]
    "Make HOST the host value of the leaf V points to. No owner changes."
    (put (region-at heap (get v 1)) :host host))

  (defn let-go [heap]
    "Record that a step took a pointer out of a register or of a region's
     value, so the run sweeps after the step."
    (put heap :let-go true))

  (defn among? [items v]
    "Whether ITEMS hold the pointer V."
    (any? (fn [x] (and (pointer? x) (= (get x 1) (get v 1)))) items))

  (defn store [heap v items]
    "Make ITEMS the items of the region V points to. No owner changes, and a
     pointer the region held that ITEMS lack is let go of."
    (def region (region-at heap (get v 1)))
    (unless (all? (fn [x] (or (not (pointer? x)) (among? items x)))
                  (get region :items))
      (let-go heap))
    (put region :items (freeze items)))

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

  (defn doomed [heap n]
    "The numbers of the region N and of each region its free frees: each region
     N owns, but one that N's fiber has freed where N is a fiber value that is
     not freed."
    (def parent (region-at heap n))
    (def regions (get heap :regions))
    (defn passed? [region]
      "Whether the free of N passes over REGION, which N's fiber freed."
      (and (= :fiber (get parent :shape)) (not (get parent :freed))
           (get region :freed)))
    (reduce (fn [all r]
              (let [region (region-at heap r)]
                (if (or (not (= n (get region :owner))) (passed? region))
                  all
                  (concat all (doomed heap r))))) [n] (range (length regions))))

  (defn free [heap v at]
    "Free at AT the region V points to, and every region its free reaches;
     :twice for one freed before."
    (when (pointer? v)
      (let [all (seq->set (doomed heap (get v 1)))]
        (each r in (filter (fn [r] (has? all r))
                           (range (length (get heap :regions))))
          (let [region (region-at heap r)]
            (if (get region :freed)
              (note heap
                    {:verdict :twice :at at :region r :freed (get region :freed)})
              (put region :freed at)))))))

  (defn regions-of [heap]
    "One struct for each region HEAP holds, in the order the run made them:
     the point that made it, and the point that first freed it, or nil."
    (freeze (->array (map (fn [r] {:made (get r :made) :freed (get r :freed)})
                          (get heap :regions)))))

  {:make-heap make-heap
   :regions-of regions-of
   :pointer? pointer?
   :inline? inline?
   :immediate? immediate?
   :region-at region-at
   :note note
   :let-go let-go
   :shape-of shape-of
   :items-of items-of
   :alloc alloc
   :alloc-closure alloc-closure
   :function-of function-of
   :alloc-leaf alloc-leaf
   :host-of host-of
   :store-leaf store-leaf
   :store store
   :outside? outside?
   :constant-of constant-of
   :give-outside give-outside
   :move-into move-into
   :move-out move-out
   :free free})
