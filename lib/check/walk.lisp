(elle/epoch 22)
; audited: 2026-12-05
;; The depth-first walk over every choice sequence whose sum is at most a depth, as the source of each next case.
;; docs/stdlib/check.md
;; docs/stdlib/check/overview.md

(fn [&named form]
  (defn successor [record depth]
    "The form that begins the choice sequence after RECORD's, in lexicographic
     order among those whose sum is at most DEPTH, or nil when none does. The
     last choice that can grow by one grows, and every draw after it answers
     0 past the end of the form."
    (let [choices (record :choices)
          bounds (record :bounds)
          sums @[0]]
      (each c in choices
        (push sums (+ (get sums (- (length sums) 1)) c)))
      (var i (- (length choices) 1))
      (var found nil)
      (while (and (nil? found) (>= i 0))
        (let [c (get choices i)
              bound (get bounds i)]
          (when (and (< (+ c 1) bound) (<= (+ (get sums i) c 1) depth))
            (assign
              found
              (form:of-choices (concat (slice choices 0 i) [(+ c 1)])
                               (slice bounds 0 (+ i 1))))))
        (assign i (- i 1)))
      found))

  (defn sources [depth]
    "A function of the case before that answers the source of the next choice
     sequence whose sum is at most DEPTH: the empty sequence first, then each
     in lexicographic order, and nil once none is left. A draw past the end
     of a sequence answers 0."
    (fn [previous]
      (if (nil? previous)
        (form:replay (form:of-choices [] []))
        (let [next (successor (previous :record) depth)]
          (when next (form:replay next))))))

  {:sources sources})
