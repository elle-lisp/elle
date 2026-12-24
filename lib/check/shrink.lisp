(elle/epoch 22)
; audited: 2026-12-23
;; The shrinker: steps that each propose simpler forms at one draw, and the sweeps that run them until none keeps a case.
;; docs/stdlib/check/shrink.md
;; docs/stdlib/check/overview.md
;; docs/stdlib/check/failure.md
;;
;; A step is a function of the index of one draw of the case the shrinker
;; holds, and of that draw. It asks the form for its candidates, runs them in
;; order, and answers the first case that is the same failure as the held
;; case and is simpler, or nil.

(fn [&named form source case edits pace]
  (defn shrink [g prop failure limit]
    "A simpler case that is the same failure as FAILURE, with `:minimal`
     true when the sweeps find no further improvement. Past LIMIT candidates
     the shrinker stops, and `:minimal` is false."
    (var best failure)
    (def ran @||)
    (var stopped false)
    (defn held []
      "The form of the case the shrinker holds."
      (form:of (best :record)))
    (defn attempt [candidate]
      "The case the form CANDIDATE makes when CANDIDATE is simpler than
       BEST's, and the case is the same failure as BEST and is simpler, or
       nil. Nil for a candidate that ran before. Once LIMIT candidates ran,
       nil, and the shrinker stops."
      (cond
        (not (form:simpler? candidate (held))) nil
        (contains? ran candidate) nil
        (>= (length ran) limit)
          (begin
            (assign stopped true)
            nil)
        true
          (let [c (case:run-case g prop (form:replay candidate))]
            (add ran candidate)
            (when (and (case:same? c best)
                       (form:simpler? (form:of (c :record)) (held)))
              c))))

    (defn search [xs f]
      "Try F in order until a case is kept or the budget stops the search."
      (each x in xs
        (when stopped (break nil))
        (let [kept (f x)]
          (when kept (break kept)))))

    ; ── the steps ───────────────────────────────────────────────────────
    (defn delete-runs [i d]
      "Delete a run of the elements of D's array, the longest first. D's
       choice chose the length, so a run no longer than it leaves the array
       the elements it must hold."
      (when (d :elements)
        (search (range (d :choice) 0 -1)
                (fn [k]
                  (search (range (+ (- (length (d :elements)) k) 1))
                          (fn [from]
                            (attempt (form:without-elements (best :record) i
                                       from k))))))))
    (defn delete-draw [i d]
      "Delete draw I, as each form the deletion of it proposes."
      (search (form:deletions (best :record) i) attempt))
    (defn swap-calls [i d]
      (edits:swap-calls (best :record) (best :spans) i search attempt))
    (defn combine-elements [i d]
      (edits:combine-elements (best :record) i d search attempt))
    (defn sort-elements [i d]
      (edits:sort-elements (best :record) (d :elements) search attempt))
    (defn zero-block [i d]
      (when (> (d :choice) 0)
        (let [record (best :record)]
          (search (range (- (source:draw-count record) 1) i -1)
                  (fn [j]
                    (when (> ((source:draw-at record j) :choice) 0)
                      (attempt (form:zeroed-block record i (+ j 1)))))))))
    (defn least [v keep]
      "The case (KEEP c) answers for the smallest C below V that keeps one: C
       is 0 first, then a binary search between 0 and V. Nil when V is 0."
      (when (> v 0)
        (or (keep 0)
            (let [@lo 0
                  @hi v
                  @found nil]
              (while (and (not stopped) (> (- hi lo) 1))
                (let [mid (+ lo (bit/shr (- hi lo) 1))
                      c (keep mid)]
                  (if c
                    (begin
                      (assign hi mid)
                      (assign found c))
                    (assign lo mid))))
              found))))
    (defn lower [i d]
      "Lower D's choice to the smallest choice that keeps the failure."
      (least (d :choice)
             (fn [c] (attempt (form:with-choice (best :record) i c)))))
    (defn lower-equal [i d]
      "Lower D's choice, and the choice of each later draw that holds it, to
       one smaller choice."
      (when (> (d :choice) 0)
        (let [v (d :choice)
              record (best :record)
              group (filter (fn [j] (= v ((source:draw-at record j) :choice)))
                            (range i (source:draw-count record)))]
          (when (> (length group) 1)
            (least v (fn [c] (attempt (form:lowered record group (- v c)))))))))
    (defn lower-pair [i d]
      "Lower D's choice and a later draw's choice by one amount, the first
       later draw first."
      (let [record (best :record)]
        (search (range (+ i 1) (source:draw-count record))
                (fn [j]
                  (let [m (min (d :choice) ((source:draw-at record j) :choice))]
                    (least m
                           (fn [c] (attempt (form:lowered record [i j] (- m c))))))))))
    (defn move [i d]
      "Move an even amount from D's choice to the choice of a later draw of
       its bound, the first later draw first. A move of 2 that keeps a case
       starts a search for the largest move that keeps one."
      (when (>= (d :choice) 2)
        (let [record (best :record)
              half (bit/shr (d :choice) 1)]
          (search (range (+ i 1) (source:draw-count record))
                  (fn [j]
                    (when (= (d :bound) ((source:draw-at record j) :bound))
                      (let [by (fn [k] (attempt (form:moved record i j (* 2 k))))]
                        (when-let [probe (by 1)]
                          (or (least (- half 1) (fn [t] (by (- half t)))) probe)))))))))

    (defn lower-ratio [i d]
      (edits:lower-ratio (best :record) i d search least attempt))
    (defn lower-and-delete [i d]
      (edits:lower-and-delete (best :record) (best :spans) i d search attempt))
    (defn merge-elements [i d]
      (edits:merge-elements (best :record) i d search attempt))

    ; Try structural edits before lowering choices. Lower related choices
    ; before lowering single choices, which can discard the relation.
    (def structural
      [delete-runs combine-elements sort-elements swap-calls delete-draw])
    (def sweeps
      [[false [zero-block lower-equal lower-pair move]] [false [lower]]])
    ; These have the most candidates on a long case, or serve a relation that
    ; few cases hold. So they wait until no other step keeps one, and a case
    ; they keep goes back to the others.
    (def last-steps [lower-ratio merge-elements lower-and-delete])
    (defn try-steps [steps i]
      "The first case that one of STEPS answers at draw I of BEST, or nil."
      (let [d (source:draw-at (best :record) i)]
        (search steps (fn [step] (step i d)))))
    (defn hold [kept]
      "Hold KEPT when it is a case. Whether it is one."
      (when kept (assign best kept))
      (not (nil? kept)))
    (defn sweep [again steps]
      "Yield, then run STEPS at each draw of BEST, and keep the first case
       one answers. Whether any step kept a case."
      (pace:pause)
      (var improved false)
      (var i 0)
      (while (and (not stopped) (< i (source:draw-count (best :record))))
        (let [kept? (hold (try-steps steps i))]
          (when kept? (assign improved true))
          (unless (and kept? again) (assign i (+ i 1)))))
      improved)
    (var improved true)
    (while (and improved (not stopped))
      (assign improved (sweep true structural))
      (when (and (not stopped)
                 (hold (edits:hoist (best :record) (best :spans) search attempt)))
        (assign improved true))
      (each [again steps] in sweeps
        (when (and (not stopped) (sweep again steps)) (assign improved true)))
      (unless (or improved stopped)
        (pace:pause)
        (assign
          improved
          (hold (search (range (source:draw-count (best :record)))
                        (fn [i] (try-steps last-steps i)))))))
    (put best :minimal (not stopped)))

  {:shrink shrink})
