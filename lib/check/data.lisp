(elle/epoch 22)
; audited: 2026-12-21
;; The generators of data: bytes, structs, arrays of distinct values, sets and nested values, each built from the generators of gen.lisp.
;; docs/stdlib/check/data.md
;; docs/stdlib/check/arguments.md
;; docs/stdlib/check/overview.md

(fn [&named errors gen reflect back]
  (defn bytes-of [most &named @min]
    "A generator of MIN to MOST bytes, drawn as an array of integers from 0
     to 255, so the shrinker deletes a byte; MIN is 0 by default."
    (default min 0)
    (errors:expect-sizes "bytes" min most)
    (gen:map (fn [xs] (apply bytes xs))
             (gen:array-of (gen:int 0 255) most :min min)
             :from (fn [v] (when (bytes? v) (->array v)))))

  (defn struct-of [shape]
    "A generator of a struct with each key of the struct SHAPE, holding a
     value of that key's generator. It draws the values as a tuple does, in
     the order (keys SHAPE) gives the keys, so each value is a part of its
     own."
    (errors:expect (struct? shape) "struct" "shape to be a struct" shape)
    (let [ks (->array (keys shape))
          gs (map (fn [k] (get shape k)) ks)]
      (each g in gs
        (errors:expect-fn "struct" "each value of shape" g))
      (gen:map (fn [vs]
                 (from-pairs (map (fn [i] [(get ks i) (get vs i)])
                                  (->array (range (length ks))))))
               (apply gen:tuple gs)
               :from (fn [v]
                       (when (struct? v)
                         (map (fn [k] (get v k)) ks))))))

  (defn distinct-of [what g most min]
    "A generator of the distinct values of an array of MIN to MOST values of
     G, the first of each that a set holds as one. A case that keeps fewer
     than MIN values skips. WHAT names the caller in an :argument-error."
    (errors:expect-fn what "g" g)
    (errors:expect-sizes what min most)
    (let [whole (back:array-of g min most)]
      (reflect:part (fn [draw]
                      (let [xs (distinct (draw g min most))]
                        (gen:assume (>= (length xs) min))
                        xs)) [g]
                    (fn [v]
                      (when (and (array? v) (= (length v) (length (distinct v))))
                        (whole v))))))

  (defn unique [g most &named @min]
    "A generator of an array of MIN to MOST values of G, no two of them
     equal; MIN is 0 by default."
    (default min 0)
    (distinct-of "unique" g most min))

  (defn set-of [g most &named @min]
    "A generator of a set of MIN to MOST values of G, drawn as `unique`
     draws them; MIN is 0 by default."
    (default min 0)
    (gen:map (fn [xs] (apply set xs)) (distinct-of "set-of" g most min)
             :from (fn [v] (when (set? v) (->array v)))))

  (defn recursive [leaf extend depth]
    "A generator of a value of LEAF, or of a value nested at most DEPTH
     levels. Each level is (one-of [LEAF (EXTEND inner)]), where inner is the
     level below, and level 0 is (one-of [LEAF]). Choice 0 picks LEAF at
     every level, so the enumeration ends. A value starts with the same draw
     at every level, so the shrinker can hoist it."
    (errors:expect-fn "recursive" "leaf" leaf)
    (errors:expect-fn "recursive" "extend" extend)
    (errors:expect-count "recursive" "depth" depth)
    (var level (gen:one-of [leaf]))
    (repeat depth
      (let [outer (extend level)]
        (errors:expect (fn? outer) "recursive" "extend to return a function"
                       outer)
        (assign level (gen:one-of [leaf outer]))))
    level)

  {:bytes bytes-of
   :struct struct-of
   :unique unique
   :set-of set-of
   :recursive recursive})
