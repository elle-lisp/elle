(elle/epoch 22)
; audited: 2026-12-24
;; The pairs of edges: the edges of each draw, the pairs no tested case held, and the source of each case aimed at one of them.
;; docs/stdlib/check/pairs.md
;; docs/stdlib/check/overview.md
;;
;; A slot is one draw that takes part: how many draws came before it, as
;; `:at`, its `:edges`, and as `:base` the number of its first edge. Each edge
;; of each slot has a number of its own, counting up from that base, and the
;; code below names an edge by its number.
;;
;; A row holds the edge each draw of a case answered, or nil for a draw that
;; takes no part. An aim is a struct of the `:edges` a case must hold, none,
;; one or two, and the `:row` of a case that held their slots.

(fn [&named source case]
  (def most-slots 16)
  (def few 8)

  (defn edges-of [n bias]
    "The choices the phase gives a draw of bound N and BIAS."
    (let [named (cond
                  (array? bias) bias
                  (and (struct? bias) (has? bias :number)) (get bias :number)
                  true nil)]
      (cond
        (and named (not (empty? named)))
          (sort (distinct (concat [0] named)))
        (= bias :length)
          (->array (range (min n 3)))
        (<= n few) (->array (range n))
        true [])))

  (defn key-of [a b]
    "One integer that names the pair of the numbers A and B, in any order."
    (+ (bit/shl (min a b) 31) (max a b)))

  (defn sources [g most]
    "A function of the case before that answers the source of the next case of G
     that holds a new pair, or nil once each pair it found was tried or G ran
     MOST times. It runs G alone to find each case."
    (def slots @{})
    (def slot-of @[])
    (def choice-of @[])
    ; What the cases to test hold: each edge, and the key of each pair.
    (def held @||)
    (def held-pairs @||)
    ; The key of the bases of each two slots that one case had. A slot alone
    ; is a pair with itself.
    (def met @||)
    ; The slots to aim at, one or two, each with the row of a case that had
    ; them. Each edge alone goes first, since it can lead to other slots.
    (def singles @[])
    (def doubles @[])

    (defn slot-at [at n bias]
      "The slot of the draw of bound N and BIAS that AT draws came before, or
       nil when it takes no part."
      (let [key [at n bias]]
        (unless (has? slots key)
          (let [edges (edges-of n bias)]
            (put slots key
                 (when (> (length edges) 1)
                   {:at at :base (length slot-of) :edges edges}))
            (when-let [slot (get slots key)]
              (each c in edges
                (push slot-of slot)
                (push choice-of c)))))
        (get slots key)))

    (defn numbers [slot]
      "The number of each edge of SLOT."
      (range (slot :base) (+ (slot :base) (length (slot :edges)))))

    (defn in-slot? [e slot]
      "Whether E, the number of an edge, is one of SLOT's."
      (= ((get slot-of e) :base) (slot :base)))

    (defn new-pairs [e others]
      "How many pairs of the edge E and one of OTHERS no case held."
      (let [@k 0]
        (each o in others
          (unless (contains? held-pairs (key-of e o)) (assign k (+ k 1))))
        k))

    (defn fill [slot kept others]
      "The edge of SLOT that makes the most new pairs with OTHERS: KEPT, unless
       another makes more."
      (let [@best kept
            @most (new-pairs kept others)]
        (each e in (numbers slot)
          (let [k (new-pairs e others)]
            (when (> k most)
              (assign best e)
              (assign most k))))
        best))

    (defn aimed-at [aim exact? row]
      "[choose strayed?]: the chooser of a case that holds the edges of AIM, and
       whether a draw AIM does not name answered other than in AIM's row. The
       chooser pushes the edge of each draw onto ROW. A draw AIM does not name
       answers as in AIM's row when EXACT?, and else the edge that makes the
       most new pairs with AIM's edges and those answered so far."
      (let [@taken 0
            @strayed false
            before (aim :row)
            others (thaw (aim :edges))]
        (defn free-edge [slot]
          (let [at (slot :at)
                then (when (< at (length before)) (get before at))
                kept (if (and then (in-slot? then slot)) then (slot :base))
                e (if exact? kept (fill slot kept others))]
            (when (not (= e kept)) (assign strayed true))
            (push others e)
            e))
        (defn edge-for [slot]
          (or (each e in (aim :edges)
                (when (in-slot? e slot) (break e))) (free-edge slot)))
        [(fn [n bias]
           (let [slot (when (< taken most-slots) (slot-at (length row) n bias))]
             (if (nil? slot)
               (begin
                 (push row nil)
                 0)
               (let [e (edge-for slot)]
                 (push row e)
                 (assign taken (+ taken 1))
                 (get choice-of e))))) (fn [] strayed)]))

    (defn meet [p q queue row]
      "Push the slots P and Q onto QUEUE with ROW, once for each two slots."
      (let [key (key-of (p :base) (q :base))]
        (unless (contains? met key)
          (add met key)
          (push queue [p q row]))))

    (defn note [row ran?]
      "Queue the slots ROW is the first to have. When RAN?, hold the edges and
       the pairs of ROW. Whether it holds a new pair."
      (let [edges (filter (fn [e] (not (nil? e))) row)
            @new false]
        (each j in (range (length edges))
          (let [b (get edges j)
                q (get slot-of b)]
            (meet q q singles row)
            (when ran? (add held b))
            (each i in (range j)
              (let [a (get edges i)
                    key (key-of a b)]
                (meet (get slot-of a) q doubles row)
                (when (and ran? (not (contains? held-pairs key)))
                  (add held-pairs key)
                  (assign new true))))))
        new))

    (defn wanted? [aim]
      "Whether no case held what AIM names."
      (let [edges (aim :edges)]
        (case (length edges)
          0 false
          1
            (not (contains? held (get edges 0)))
          (not (contains? held-pairs (key-of (get edges 0) (get edges 1)))))))

    (defn aims-at [[p q row]]
      "The aims at each edge of P when Q is P, and else at each pair of them."
      (if (= (p :base) (q :base))
        (map (fn [a] {:edges [a] :row row}) (->array (numbers p)))
        (let [out @[]]
          (each a in (numbers p)
            (each b in (numbers q)
              (push out {:edges [a b] :row row})))
          (freeze out))))

    (var aims [])
    (var at 0)
    (var single 0)
    (var double 0)
    (defn next-aim []
      "The next aim that is wanted, or nil once none is left."
      (let [@found nil
            @done false]
        (while (not (or found done))
          (cond
            (< at (length aims))
              (begin
                (when (wanted? (get aims at)) (assign found (get aims at)))
                (assign at (+ at 1)))
            (< single (length singles))
              (begin
                (assign aims (aims-at (get singles single)))
                (assign at 0)
                (assign single (+ single 1)))
            (< double (length doubles))
              (begin
                (assign aims (aims-at (get doubles double)))
                (assign at 0)
                (assign double (+ double 1)))
            true (assign done true)))
        found))

    (var aim {:edges [] :row []})
    (var exact? false)
    (var ran 0)
    (fn [_]
      (let [@src nil]
        (while (and aim (nil? src) (< ran most))
          (assign ran (+ ran 1))
          (let [row @[]
                [choose strayed?] (aimed-at aim exact? row)
                c (case:run-case g (fn [_] true) (source:recording choose))]
            (when (note (freeze row) (not (c :skipped)))
              (assign src (source:replay (c :choices))))
            (if (and (wanted? aim) (strayed?))
              (assign exact? true)
              (begin
                (assign exact? false)
                (assign aim (next-aim))))))
        src)))

  {:sources sources})
