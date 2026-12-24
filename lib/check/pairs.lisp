(elle/epoch 22)
; audited: 2026-12-24
;; The pairs of edges: the edges of each draw, the pairs no tested case held, and the source of each case aimed at one of them.
;; docs/stdlib/check/pairs.md
;; docs/stdlib/check/overview.md
;;
;; A slot is one draw that has edges: how many draws came before it, as `:at`,
;; its `:edges`, and as `:base` the number of its first edge. Each edge of each
;; slot has a number of its own, counting up from that base, and the code below
;; names an edge by its number.
;;
;; An aim holds the `:edges` a case must hold, none, one or two, and as `:from`
;; the choices of a case that had their slots.

(fn [&named source random case]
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

  (defn sources [g seed most]
    "A function of the case before that answers the source of the next case of G
     that holds a new pair, or nil once each pair it found was tried or G ran
     MOST times. It runs G alone to find each case. One stream, seeded with
     SEED, decides what the pairs leave open."
    (def next (random:stream seed))
    (def slots @{})
    (def slot-of @[])
    (def choice-of @[])
    ; What the cases to test hold: each edge, and the key of each pair.
    (def held @||)
    (def held-pairs @||)
    ; The key of the bases of each two slots that one case had. A slot alone
    ; is a pair with itself.
    (def met @||)
    ; The slots to aim at, one or two. Each edge alone goes first, since it can
    ; lead to other slots.
    (def singles @[])
    (def doubles @[])

    (defn slot-at [at n bias]
      "The slot of the draw of bound N and BIAS that AT draws came before, or
       nil when it has fewer than 2 edges."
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
      "The edge of SLOT that makes the most new pairs with OTHERS. Of edges that
       make as many, KEPT, which can be nil, or else one at random."
      (let [@best nil
            @most -1
            @ties 0]
        (each e in (numbers slot)
          (let [k (new-pairs e others)]
            (cond
              (> k most)
                (begin
                  (assign best e)
                  (assign most k)
                  (assign ties 1))
              (= k most)
                (begin
                  (assign ties (+ ties 1))
                  (when (or (= e kept)
                            (and (not (= best kept))
                                 (= 0 (random:below next ties))))
                    (assign best e))))))
        best))

    (defn aimed-at [aim exact? edges]
      "[choose strayed?]: the chooser of a case that holds the edges of AIM, and
       whether a draw AIM does not name answered other than in the case AIM is
       from. The chooser pushes the edge of each draw that takes part onto
       EDGES. When EXACT?, a draw AIM does not name answers as a replay of that
       case does."
      (let [@at -1
            @strayed false
            from (aim :from)
            usual (random:chooser next)
            others (thaw (aim :edges))]
        (defn or-kept [kept pick]
          "KEPT when EXACT? and it is not nil, else what PICK answers."
          (let [v (if (and exact? kept) kept (pick))]
            (when (and kept (not (= v kept))) (assign strayed true))
            v))
        (defn free-edge [slot then]
          (let [kept (each e in (numbers slot)
                       (when (= then (get choice-of e)) (break e)))
                e (or-kept kept (fn [] (fill slot kept others)))]
            (push others e)
            e))
        [(fn [n bias]
           (assign at (+ at 1))
           (let [slot (slot-at at n bias)
                 ; A replay answers 0 past the end of its choices.
                 then (cond
                        (< at (length from)) (get from at)
                        exact? 0
                        true nil)]
             (if (and slot (< (length edges) most-slots))
               (let [e (or (each e in (aim :edges)
                             (when (in-slot? e slot) (break e)))
                           (free-edge slot then))]
                 (push edges e)
                 (get choice-of e))
               (or-kept (when (and then (< then n)) then)
                        (fn []
                          (if slot
                            (random:pick next (slot :edges))
                            (usual n bias))))))) (fn [] strayed)]))

    (defn meet [p q entries from]
      "Push the slots P and Q onto ENTRIES with the choices FROM, once for each
       two slots. An entry counts down :left from a random place in what it aims
       at."
      (let [key (key-of (p :base) (q :base))
            size (* (length (p :edges))
                    (if (= (p :base) (q :base)) 1 (length (q :edges))))]
        (unless (contains? met key)
          (add met key)
          (push entries
                @{:p p
                  :q q
                  :from from
                  :size size
                  :left size
                  :start (random:below next size)}))))

    (defn note [edges choices ran?]
      "Add the slots that the case of CHOICES is the first to have. When RAN?,
       hold its EDGES and their pairs. Whether it holds a new pair."
      (let [@new false]
        (each j in (range (length edges))
          (let [b (get edges j)
                q (get slot-of b)]
            (meet q q singles choices)
            (when ran? (add held b))
            (each i in (range j)
              (let [a (get edges i)
                    key (key-of a b)]
                (meet (get slot-of a) q doubles choices)
                (when (and ran? (not (contains? held-pairs key)))
                  (add held-pairs key)
                  (assign new true))))))
        new))

    (defn wanted? [edges]
      "Whether no case held EDGES, those of an aim."
      (case (length edges)
        0 false
        1
          (not (contains? held (get edges 0)))
        (not (contains? held-pairs (key-of (get edges 0) (get edges 1))))))

    (defn edges-from [entry]
      "The next edges ENTRY aims at."
      (let [k (mod (+ (entry :start) (entry :left)) (entry :size))
            {:p p :q q} entry
            many (length (q :edges))]
        (put entry :left (- (entry :left) 1))
        (if (= (p :base) (q :base))
          [(+ (p :base) k)]
          [(+ (p :base) (/ k many)) (+ (q :base) (mod k many))])))

    (defn aim-from [entries]
      "A wanted aim of an entry picked at random, or nil once none is left."
      (let [@found nil]
        (while (and (nil? found) (not (empty? entries)))
          (let [i (random:below next (length entries))
                entry (get entries i)
                edges (edges-from entry)]
            (when (= 0 (entry :left))
              (let [last (pop entries)]
                (when (< i (length entries)) (put entries i last))))
            (when (wanted? edges)
              (assign found {:edges edges :from (entry :from)}))))
        found))

    ; The first run names no edge, and replays no choice, so it answers 0.
    (var aim {:edges [] :from []})
    (var exact? true)
    (var ran 0)
    (fn [_]
      (let [@src nil]
        (while (and aim (nil? src) (< ran most))
          (assign ran (+ ran 1))
          (let [edges @[]
                [choose strayed?] (aimed-at aim exact? edges)
                c (case:run-case g (fn [_] true) (source:recording choose))]
            (when (note edges (c :choices) (not (c :skipped)))
              (assign src (source:replay (c :choices))))
            (if (and (not exact?) (wanted? (aim :edges)) (strayed?))
              (assign exact? true)
              (begin
                (assign exact? false)
                (assign aim (or (aim-from singles) (aim-from doubles)))))))
        src)))

  {:sources sources})
