(elle/epoch 22)
; audited: 2026-12-14
; Reading back a native's call in leek: the region a host value is the copy of, and whether what the native answered and stored fits its :spec.
; src/leek/natives.md

(fn []
  (def {:pointer? pointer?
        :inline? inline?
        :immediate? immediate?
        :items-of items-of
        :shape-of shape-of
        :host-of host-of} ((import "./heap")))

  (defn mode-of [spec i]
    "The mode SPEC gives the argument at the position I."
    (def params (get spec :params))
    (if (< i (length params)) (get params i) (get spec :rest)))

  (defn region-of [copies x]
    "The number of the region whose copy the host value X is, or nil. Identity
     names a copy, so two regions that hold equal values have two."
    (find (fn [n] (%identical? (get copies n) x)) (keys copies)))

  (defn parts [x]
    "The host values that the pair, the array, the set or the struct X holds,
     in order, as an array of its own. A struct holds each key, then that
     key's value. Any other value holds none."
    (cond
      (pair? x) [(first x) (rest x)]
      (or (array? x) (set? x)) (->array x)
      (struct? x)
        (mapcat (fn [kv] kv) (->array (pairs x)))
      true []))

  (defn within [heap roots]
    "The set of the numbers of each region that the values ROOTS reach. The
     walk passes a freed region, as the copy of a value does."
    (def seen @||)
    (def todo (thaw roots))
    (while (not (empty? todo))
      (let [v (pop todo)]
        (when (and (pointer? v) (not (has? seen (get v 1))))
          (put seen (get v 1))
          (each item in (items-of heap v)
            (push todo item)))))
    seen)

  (defn without [items x]
    "ITEMS less the first of them that is X by identity, or nil where none is."
    (def i (find (fn [i] (%identical? x (get items i))) (range (length items))))
    (unless (nil? i)
      (concat (slice items 0 i) (slice items (+ i 1) (length items)))))

  (defn gained [was now]
    "The items NOW holds past those of WAS, or nil where NOW lacks one of them."
    (reduce (fn [left x] (when left (without left x))) now was))

  (defn fitting [heap spec vals copies]
    "A function that answers whether a call fits SPEC, from its result. The
     call hands a native the values VALS, and COPIES holds the copy of each
     region they reach. It records each mutable copy as it stands, so make it
     before the call."
    (def before
      (from-pairs (map (fn [n] [n (parts (get copies n))])
                       (filter (fn [n] (mutable? (get copies n))) (keys copies)))))
    (defn handed [pred]
      "Each of VALS at a parameter whose mode PRED holds for."
      (->array (map (fn [i] (get vals i))
                    (filter (fn [i] (pred (mode-of spec i)))
                            (range (length vals))))))
    (defn from? [x roots]
      "Whether the host value X is the copy of a region that ROOTS reach."
      (def n (region-of copies x))
      (and (not (nil? n)) (has? (within heap roots) n)))
    (defn stored-into [n]
      "Each of VALS that SPEC stores into the argument that points to the
       region N."
      (handed (fn [mode]
                (match mode
                  [:stored [:param j]] (= [:heap n] (get vals j))
                  _ false))))
    (defn store-fits? [n]
      "Whether the copy of the region N lost no item, and gained only what
       SPEC stores into it."
      (def new (gained (get before n) (parts (get copies n))))
      (def roots (stored-into n))
      (cond
        (nil? new) false
        (empty? roots) (empty? new)
        true
          (all? (fn [x] (or (immediate? x) (from? x roots))) new)))
    (defn leaf-fits? [n]
      "Whether the copy of the region N, where N holds a leaf, still equals
       the leaf, or SPEC stores into it."
      (def v [:heap n])
      (or (not (= :leaf (shape-of heap v))) (not (empty? (stored-into n)))
          (= (get copies n) (host-of heap v))))
    (defn argument [i]
      "The host value the native took as its argument at the position I."
      (def v (get vals i))
      (if (pointer? v) (get copies (get v 1)) v))
    (defn result-fits? [r]
      "Whether the host value R is a result of the kind SPEC declares."
      (match (get spec :result)
        :immediate (immediate? r)
        :fresh
          (or (inline? r)
              (and (not (immediate? r)) (nil? (region-of copies r))
                   (= (get spec :mutable) (mutable? r))
                   (let [roots (handed (fn [mode]
                                         (or (= :returned mode)
                                           (= [:stored :result] mode))))]
                     (all? (fn [x]
                             (or (nil? (region-of copies x)) (from? x roots)))
                           (parts r)))))
        [:itself i] (%identical? r (argument i))
        :alias
          (or (immediate? r) (from? r (handed (fn [mode] (= :returned mode)))))
        _ true))
    (fn [r]
      (and (all? store-fits? (keys before)) (all? leaf-fits? (keys copies))
           (result-fits? r))))

  {:mode-of mode-of :region-of region-of :parts parts :fitting fitting})
