(elle/epoch 22)
; audited: 2026-12-23
;; The form a case is kept in, its choices: the replay, which of two is simpler, and each edit the walk and the shrinker name by draw.
;; docs/stdlib/check/overview.md
;; docs/stdlib/check/shrink.md
;; docs/stdlib/check.md
;;
;; Every other submodule names a draw by its index, and an element by the
;; range of its draws. This file alone knows that a case is kept as the
;; choice of each draw, in order.

(fn [&named source]
  (defn of [record]
    "The form of the case RECORD holds."
    (record :choices))

  (defn simpler? [a b]
    "Whether the form A is simpler than B: fewer choices, or as many and a
     smaller one at the first that differs."
    (or (< (length a) (length b))
        (and (= (length a) (length b)) (= -1 (compare a b)))))

  (defn replay [f]
    "A source that replays the form F."
    (source:replay f))

  (defn of-choices [choices bounds]
    "The form whose draws answer CHOICES, each under its bound in BOUNDS."
    ; A form kept as choices needs no bounds. A caller passes them so that a
    ; form kept another way, such as bits of each bound's width, needs no
    ; change outside this file.
    (freeze choices))

  (defn spliced [f start end middle]
    "The form F with its choices from START up to END replaced by MIDDLE."
    (freeze (concat (slice f 0 start) middle (slice f end))))

  (defn deletions [record i]
    "The forms without draw I of RECORD: none for a draw of bound 1, whose
     choice is always 0, since its deletion moves each later choice to the
     draw before, as the deletion of the next draw does."
    (if (= 1 ((source:draw-at record i) :bound))
      []
      [(spliced (of record) i (+ i 1) [])]))

  (defn with-choice [record i c]
    "RECORD's form with C as the choice of draw I."
    (spliced (of record) i (+ i 1) [c]))

  (defn with-pair [record i a j b]
    "RECORD's form with A as the choice of draw I and B as that of draw J."
    (let [all (thaw (of record))]
      (put all i a)
      (put all j b)
      (freeze all)))

  (defn lowered [record is k]
    "RECORD's form with the choice of each draw in IS less K."
    (let [all (thaw (of record))]
      (each i in is
        (put all i (- (get all i) k)))
      (freeze all)))

  (defn element-span [record i j]
    "The draws of element J of the array whose length draw I chose, as
     [first end]."
    (get ((source:draw-at record i) :elements) j))

  (defn lowered-without [record i k start end]
    "RECORD's form with draw I's choice K less, and without the draws from
     START, a later draw, up to END."
    (spliced (lowered record [i] k) start end []))

  (defn without-elements [record i from k]
    "RECORD's form without the K elements of draw I's array from element FROM
     on, and with draw I's choice K less."
    (let [[start _] (element-span record i from)
          [_ end] (element-span record i (+ from k -1))]
      (lowered-without record i k start end)))

  (defn merged-elements [record i j c]
    "RECORD's form with elements J and J + 1 of draw I's array, each one draw,
     made one element of choice C, and with draw I's choice 1 less."
    (let [[start _] (element-span record i j)
          [_ end] (element-span record i (+ j 1))]
      (spliced (lowered record [i] 1) start end [c])))

  (defn swapped [record [start middle] [_ end]]
    "RECORD's form with the draws of two neighboring spans, from START to
     MIDDLE and from MIDDLE to END, each in the other's place, or nil when
     that form is not simpler."
    (let [all (of record)
          before (slice all start end)
          after (concat (slice all middle end) (slice all start middle))]
      (when (= -1 (compare after before)) (spliced all start end after))))

  (defn moved [record i j k]
    "RECORD's form with the choice of draw I less K, and the choice of draw J
     more K, up to J's bound less one."
    (let [all (thaw (of record))
          top (- ((source:draw-at record j) :bound) 1)]
      (put all i (- (get all i) k))
      (put all j (min top (+ (get all j) k)))
      (freeze all)))

  (defn joined-elements [record i left right combined]
    "Join the contents of adjacent arrays at LEFT and RIGHT, with choice
     COMBINED for their length and one fewer element in the array at I."
    (let [updated (lowered record [i] 1)]
      (spliced updated left (+ right 1)
               (concat [combined] (slice updated (+ left 1) right)))))

  (defn reindexed [record i elements j]
    "Delete element J of I's array of single-draw elements. Lower each
     valid reference above J by one, or return nil when none changes."
    (let [all (of record)
          size (length elements)
          updated (thaw all)
          @changed false
          [start end] (get elements j)]
      (each [at _] in elements
        (let [c (get all at)]
          (when (and (not (= at start)) (< j c size))
            (put updated at (- c 1))
            (assign changed true))))
      (when changed
        (put updated i (- (get all i) 1))
        (spliced updated start end []))))

  (defn element-choices [all [start end]]
    (slice all start end))

  (defn unsorted? [record elements]
    "Whether any adjacent elements are out of order by their choices."
    (let [all (of record)]
      (each j in (range (- (length elements) 1))
        (let [a (element-choices all (get elements j))
              b (element-choices all (get elements (+ j 1)))]
          (when (= 1 (compare a b)) (break true))))))

  (defn sorted-run [record elements start count]
    "Sort COUNT elements from START by their choices, moving whole elements."
    (let [run (slice elements start (+ start count))
          all (of record)
          sorted (sort (map (fn [span] (element-choices all span)) run))
          a (get (get run 0) 0)
          b (get (get run -1) 1)]
      (spliced all a b (fold concat [] sorted))))

  (defn zeroed-block [record i end]
    "Set the choices from I up to END to zero."
    (spliced (of record) i end (map (fn [_] 0) (range i end))))

  (defn hoisted [record start end a b]
    "Replace the draws from START up to END with the draws from A up to B."
    (let [all (of record)]
      (spliced all start end (slice all a b))))

  {:of of
   :simpler? simpler?
   :replay replay
   :of-choices of-choices
   :deletions deletions
   :with-choice with-choice
   :with-pair with-pair
   :lowered lowered
   :lowered-without lowered-without
   :without-elements without-elements
   :merged-elements merged-elements
   :swapped swapped
   :moved moved
   :joined-elements joined-elements
   :reindexed reindexed
   :unsorted? unsorted?
   :sorted-run sorted-run
   :zeroed-block zeroed-block
   :hoisted hoisted})
