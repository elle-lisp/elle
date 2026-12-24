(elle/epoch 22)
; audited: 2026-12-23
;; The search for coordinated edits of repeated draws and generator calls.
;; docs/stdlib/check/overview.md
;; docs/stdlib/check/shrink.md

(fn [&named form source]
  (defn array-length-draw? [record start end]
    (when (< start end)
      (let [elements (get (record :elements) start)]
        (and elements
             (= end (if (empty? elements) (+ start 1) (get (get elements -1) 1)))))))

  (defn joined [record i elements j]
    "Join adjacent elements J and J + 1 when each consists of one array."
    (let [[left right] (get elements j)
          [_ end] (get elements (+ j 1))]
      (when (and (array-length-draw? record left right)
                 (array-length-draw? record right end))
        (let [a (source:draw-at record left)
              b (source:draw-at record right)
              lo (- (length (a :elements)) (a :choice))
              combined (+ (a :choice) (length (b :elements)))]
          (when (and (= lo (- (length (b :elements)) (b :choice)))
                     (= (a :bound) (b :bound)) (< combined (a :bound)))
            (form:joined-elements record i left right combined))))))

  (defn single-draws? [elements]
    "Whether each of ELEMENTS is one draw."
    (all? (fn [[start end]] (= end (+ start 1))) elements))

  (defn combine-elements [record i d search attempt]
    (when (and (d :elements) (> (d :choice) 0))
      (let [elements (d :elements)
            size (length elements)]
        (or (search (range (- size 1))
                    (fn [j]
                      (when-let [candidate (joined record i elements j)]
                        (attempt candidate))))
            ; Only single-draw elements can each represent one index choice.
            (when (single-draws? elements)
              (search (range size)
                      (fn [j]
                        (when-let [candidate (form:reindexed record i elements j)]
                          (attempt candidate)))))))))

  (defn sort-elements [record elements search attempt]
    (when (and elements (> (length elements) 2) (form:unsorted? record elements))
      (let [size (length elements)]
        (search (range size 2 -1)
                (fn [k]
                  (search (range (+ (- size k) 1))
                          (fn [j]
                            (attempt (form:sorted-run record elements j k)))))))))

  (defn inside? [[start end] [outer-start outer-end]]
    "Whether the span [START END] lies inside another span, the outer one."
    (and (<= outer-start start) (<= end outer-end)
         (not (and (= start outer-start) (= end outer-end)))))

  (defn swap-calls [record calls i search attempt]
    "Swap the call that starts at draw I with a call that starts where it
     ends, inside the same calls, when the swap makes a simpler form."
    (let [by-start (group-by first calls)]
      (search (or (get by-start i) [])
              (fn [a]
                (search (or (get by-start (get a 1)) [])
                        (fn [b]
                          (when (all? (fn [c] (= (inside? a c) (inside? b c)))
                                      calls)
                            (when-let [candidate (form:swapped record a b)]
                              (attempt candidate)))))))))

  (defn hoist [record calls search attempt]
    "Try replacing a generator call's draws with those of a call inside it."
    (let [spans (sort (distinct calls))
          by-start (group-by first spans)
          bounds (record :bounds)]
      (defn from-parent [[start end]]
        (let [bound (get bounds start)]
          (defn from-start [a]
            ; A fixed selector can become the simplest branch.
            (when (or (= (get bounds a) bound) (= (get bounds a) 1))
              (when-let [children (get by-start a)]
                (search children
                        (fn [[_ b]]
                          (when (<= b end)
                            (attempt (form:hoisted record start end a b))))))))
          (unless (= bound 1)
            (search (range (+ start 1) end) from-start))))
      (search spans from-parent)))

  (defn lower-and-delete [record calls i d search attempt]
    "Lower D's choice by 1 without the draws of one later call, or by K
     without K consecutive later draws, the largest K first."
    (when (> (d :choice) 0)
      (let [count (source:draw-count record)
            after (+ i 1)
            without (fn [k start end]
                      (attempt (form:lowered-without record i k start end)))]
        ; A call of one draw is also a run of one draw.
        (or (search (filter (fn [[start end]]
                              (and (>= start after) (> (- end start) 1)))
                            (distinct calls))
                    (fn [[start end]] (without 1 start end)))
            (search (range (min (d :choice) (- count after)) 0 -1)
                    (fn [k]
                      (search (range after (+ (- count k) 1))
                              (fn [start] (without k start (+ start k))))))))))

  (defn merge-elements [record i d search attempt]
    "Merge two neighboring elements of D's array into one whose choice is the
     sum of theirs, or that sum plus 1, when the draw can answer it."
    (let [elements (d :elements)]
      (when (and elements (> (d :choice) 0) (single-draws? elements))
        (search (range (- (length elements) 1))
                (fn [j]
                  (let [a (source:draw-at record (get (get elements j) 0))
                        b (source:draw-at record (get (get elements (+ j 1)) 0))
                        sum (+ (a :choice) (b :choice))]
                    (search [sum (+ sum 1)]
                            (fn [c]
                              (when (< c (a :bound))
                                (attempt (form:merged-elements record i j c)))))))))))

  (def largest-part 16)

  ; The ways check:int names a number by its choice: from 0, from 1, and
  ; across 0, where a positive number has an odd choice. Each holds the size
  ; of the number a choice names, and the choice that names a size with the
  ; sign the choice C has.
  (def readings
    [{:size (fn [c] c) :choice (fn [_ size] size)}
     {:size (fn [c] (+ c 1)) :choice (fn [_ size] (max 0 (- size 1)))}
     {:size (fn [c] (bit/shr (+ c 1) 1))
      :choice (fn [c size]
                (if (odd? c)
                  (max 0 (- (* 2 size) 1))
                  (* 2 size)))}])

  (defn divisor [a b]
    "The greatest common divisor of A and B."
    (if (= b 0) a (divisor b (rem a b))))

  (defn at-ratio [a b {:size size :choice choice}]
    "The scale of the sizes that A and B, two choices above 0, name in one
     reading, and a function of a smaller scale that answers their choices at
     it. Nil when their ratio in lowest terms is 1:1, or has a part past
     LARGEST-PART."
    (let [scale (divisor (size a) (size b))
          p (/ (size a) scale)
          q (/ (size b) scale)]
      (when (and (not (= p q)) (<= (max p q) largest-part))
        [scale (fn [s] [(choice a (* p s)) (choice b (* q s))])])))

  (defn lower-ratio [record i d search least attempt]
    "Lower D's choice and a later draw's choice while the numbers they name
     keep their ratio, the first later draw first."
    (let [a (d :choice)]
      (defn with-draw [j]
        (let [b ((source:draw-at record j) :choice)]
          (defn in-reading [reading]
            (when-let [[scale choices-at] (at-ratio a b reading)]
              (least scale
                     (fn [s]
                       (let [[a b] (choices-at s)]
                         (attempt (form:with-pair record i a j b)))))))
          (when (> b 0) (search readings in-reading))))
      (when (> a 0)
        (search (range (+ i 1) (source:draw-count record)) with-draw))))

  {:combine-elements combine-elements
   :sort-elements sort-elements
   :swap-calls swap-calls
   :hoist hoist
   :lower-ratio lower-ratio
   :lower-and-delete lower-and-delete
   :merge-elements merge-elements})
