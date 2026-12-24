(elle/epoch 22)
; audited: 2026-12-23
;; The explanation of a shrunk case: each generator call varied by a splice, and the path of each part whose value does not matter.
;; docs/stdlib/check/explain.md
;; docs/stdlib/check/overview.md

(fn [&named source random case pace]
  (defn differences [a b path out]
    "Push onto OUT the path of each place below PATH where the values A and B
     differ. Two functions never differ, since a replay makes new ones."
    (cond
      (= a b) nil
      (and (fn? a) (fn? b)) nil
      (and (array? a) (array? b) (= (length a) (length b)))
        (each k in (range (length a))
          (differences (get a k) (get b k) (freeze (concat path [k])) out))
      (and (struct? a) (struct? b) (= (keys a) (keys b)))
        (each k in (keys a)
          (differences (get a k) (get b k) (freeze (concat path [k])) out))
      true (push out path)))

  (defn common-prefix [paths]
    "The longest path that begins each path of PATHS."
    (let [p (get paths 0)
          @n (length p)]
      (each q in paths
        (let [@k 0]
          (while (and (< k n) (< k (length q)) (= (get q k) (get p k)))
            (assign k (+ k 1)))
          (assign n k)))
      (freeze (slice p 0 n))))

  (defn at-or-below? [q p]
    "Whether the path Q is the path P or a path below it."
    (and (>= (length q) (length p)) (= (freeze (slice q 0 (length p))) p)))

  (defn inside? [[start end] [outer-start outer-end]]
    "Whether the span [START END] lies inside another span, or is that span."
    (and (<= outer-start start) (<= end outer-end)))

  (defn simplest [_ _]
    "The chooser that answers choice 0 to every draw."
    0)

  (defn vary [g prop c span trials make-chooser]
    "[free? home]: whether the call at SPAN of the case C is free after one
     variation to its simplest value and TRIALS, each from a chooser that
     MAKE-CHOOSER makes, and the path of the part it makes in C's value, or
     nil when no variation changed the value. It yields before the first
     variation."
    (pace:pause)
    (let [choices ((c :record) :choices)
          @ran 0
          @failed 0
          diffs @[]]
      (each i in (range (+ trials 1))
        (let [pick (if (= i 0) simplest (make-chooser))
              v (case:run-case g prop
                               (source:splice choices (c :spans) span pick))]
          (unless (v :skipped)
            (assign ran (+ ran 1))
            (when (case:same? v c) (assign failed (+ failed 1)))
            (unless (= (v :failed-in) :generator)
              (differences (c :value) (v :value) [] diffs)))))
      [(and (> ran 0) (= ran failed) (>= (* 2 ran) (+ trials 1)))
       (unless (empty? diffs) (common-prefix diffs))]))

  (defn free [g prop c trials seed]
    "The path of each free part of the value of the case C, which failed
     where PROP fails on G's value: each generator call varied once to its
     simplest value and TRIALS times from choosers seeded with SEED, outer
     calls first."
    (if (or (= trials 0) (not (= :property (c :failed-in))))
      []
      (let [make-chooser (random:choosers seed)
            spans (map (fn [[s e]] [s (- e)])
                       (sort (map (fn [[s e]] [s (- e)]) (distinct (c :spans)))))
            free-spans @[]
            free-homes @[]
            fixed-homes @[]]
        (each span in spans
          (unless (any? (fn [f] (inside? span f)) free-spans)
            (let [[free? home] (vary g prop c span trials make-chooser)]
              (when free? (push free-spans span))
              (when home (push (if free? free-homes fixed-homes) home)))))
        (freeze (sort (distinct (filter (fn [p]
                                          (not
                                            (any? (fn [q] (at-or-below? q p))
                                              fixed-homes))) free-homes)))))))

  (defn mark [v path k]
    "V with the symbol _ in place of its part at PATH from index K on."
    (if (= k (length path))
      '_
      (put v (get path k) (mark (get v (get path k)) path (+ k 1)))))

  (defn marked [v paths]
    "V with the symbol _ in place of the part at each path of PATHS."
    (fold (fn [acc p] (mark acc p 0)) v paths))

  {:free free :marked marked})
