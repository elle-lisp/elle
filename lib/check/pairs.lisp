(elle/epoch 22)
; audited: 2026-12-24
;; The pairs of edges: the pairs no tested case held, and the source of each case aimed at one of them.
;; docs/stdlib/check/pairs.md
;; docs/stdlib/check/overview.md
;;
;; slots.lisp numbers the edges, and the code below names an edge by its number.
;; An aim holds the `:edges` a case must hold, none, one or two, and as `:from`
;; the choices of a case that had their slots.

(fn [&named source random case slots]
  (def most-slots 16)

  (defn key-of [a b]
    "One integer that names the pair of the numbers A and B, in any order."
    (+ (bit/shl (min a b) 31) (max a b)))

  (defn sources [g seed most]
    "A function of the case before that answers the source of the next case of G
     that holds a new pair, or nil once each pair it found was tried or G ran
     MOST times. It runs G alone to find each case. One stream, seeded with
     SEED, decides what the pairs leave open."
    (def next (random:stream seed))
    (def table (slots:table))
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
    ; The aims that a skip kept out, and how many of them had another turn.
    (def waiting @[])
    (var turn 0)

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
        (each e in (table:numbers slot)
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

    (defn aimed-at [aim mode edges]
      "[choose strayed?]: the chooser of a case that holds the edges of AIM, and
       whether a draw AIM does not name answered other than in the case AIM is
       from. The chooser pushes the edge of each draw that takes part onto
       EDGES. MODE says how a draw AIM does not name answers: :replay as a
       replay of that case, :new with the edge that makes the most new pairs,
       and :any with an edge at random."
      (let [@at -1
            @strayed false
            from (aim :from)
            usual (random:chooser next)
            others (thaw (aim :edges))]
        (defn or-kept [kept pick]
          "KEPT in a :replay when it is not nil, else what PICK answers."
          (let [v (if (and (= mode :replay) kept) kept (pick))]
            (when (and kept (not (= v kept))) (assign strayed true))
            v))
        (defn free-edge [slot then]
          (let [kept (each e in (table:numbers slot)
                       (when (= then (table:choice e)) (break e)))
                e (or-kept kept
                           (fn []
                             (if (= mode :any)
                               (+ (slot :base)
                                  (random:below next (length (slot :edges))))
                               (fill slot kept others))))]
            (push others e)
            e))
        [(fn [n bias]
           (assign at (+ at 1))
           (let [slot (table:slot-at at n bias)
                 ; A replay answers 0 past the end of its choices.
                 then (cond
                        (< at (length from)) (get from at)
                        (= mode :replay) 0
                        true nil)]
             (if (and slot (< (length edges) most-slots))
               (let [e (or (each e in (aim :edges)
                             (when (slots:same? (table:slot e) slot) (break e)))
                           (free-edge slot then))]
                 (push edges e)
                 (table:choice e))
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
                    (if (slots:same? p q) 1 (length (q :edges))))]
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
                q (table:slot b)]
            (meet q q singles choices)
            (when ran? (add held b))
            (each i in (range j)
              (let [a (get edges i)
                    key (key-of a b)]
                (meet (table:slot a) q doubles choices)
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
        (if (slots:same? p q)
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

    (defn waiting-aim []
      "The next aim that waits and is still wanted, or nil."
      (let [@found nil]
        (while (and (nil? found) (< turn (length waiting)))
          (let [aim (get waiting turn)]
            (assign turn (+ turn 1))
            (when (wanted? (aim :edges)) (assign found aim))))
        found))

    ; The first run names no edge, and replays no choice, so it answers 0.
    (var aim {:edges [] :from []})
    (var mode :replay)
    (defn advance []
      "Move to the next aim: one not tried yet, or else one that waits."
      (let [fresh (or (aim-from singles) (aim-from doubles))]
        (assign mode (if fresh :new :any))
        (assign aim (or fresh (waiting-aim)))))
    (var ran 0)
    (fn [_]
      (let [@src nil]
        (while (and aim (nil? src) (< ran most))
          (assign ran (+ ran 1))
          (let [edges @[]
                [choose strayed?] (aimed-at aim mode edges)
                c (case:run-case g (fn [_] true) (source:recording choose))]
            (when (note edges (c :choices) (not (c :skipped)))
              (assign src (source:replay (c :choices))))
            (let [missed? (wanted? (aim :edges))]
              (if (and missed? (= mode :new) (strayed?))
                (assign mode :replay)
                (begin
                  (when (and missed? (or (c :skipped) (= mode :any)))
                    (push waiting aim))
                  (advance))))))
        src)))

  {:sources sources})
