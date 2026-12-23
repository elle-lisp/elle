(elle/epoch 22)
; audited: 2026-12-21
;; The grapheme cluster a case draws: the kinds of code point, the states of UAX #29, and the draws of one cluster, forward and back.
;; docs/stdlib/check/text.md
;; docs/stdlib/check/overview.md
;; docs/unicode.md
;;
;; `joins?` and `step` are the rules. The heads after a state and the kinds
;; that continue a cluster are both filters of `kinds` by `joins?`, so no
;; sequence of code points is left out and no two clusters join. `parse` goes
;; back by the same two filters, so it breaks a run of code points where
;; `cluster` does.

(fn []
  (def kinds
    [:ascii :other :extended-pictographic :incb-consonant :lv :lvt :l :v :t
     :regional-indicator :prepend :lf :cr :control :extend :incb-linker :zwj
     :spacing-mark])
  (def head-weights
    {:ascii 126
     :other 8
     :extended-pictographic 4
     :incb-consonant 4
     :lv 2
     :lvt 2
     :l 2
     :v 2
     :t 2
     :regional-indicator 4
     :prepend 2
     :lf 2
     :cr 2
     :control 2
     :extend 1
     :incb-linker 1
     :zwj 1
     :spacing-mark 1})
  (def printable
    (string "abcdefghijklmnopqrstuvwxyz" "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
            "0123456789" " !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~"))

  (def marks |:extend :incb-linker :zwj :spacing-mark|)
  (def controls |:cr :lf :control|)

  ; For each state, the kinds beside the marks that join it, and the kinds a
  ; random draw favors.
  (def joined
    {:l |:l :v :lv :lvt|
     :v |:v :t|
     :t |:t|
     :ri |:regional-indicator|
     :pict-zwj |:extended-pictographic|
     :linked |:incb-consonant|})
  (def favored
    {:cr |:lf|
     :prepend |:ascii|
     :l |:v :lv :lvt|
     :v |:t|
     :ri |:regional-indicator|
     :pict |:zwj|
     :pict-zwj |:extended-pictographic|
     :consonant |:incb-linker|
     :linked |:incb-consonant|})

  ; Each table fills at its first use, so a case that draws no text builds
  ; none of them. :ascii is no break class, so its code points keep a table
  ; apart from the ranges.
  (def classes @{})
  (def ascii-table @{})
  (def head-table @{})
  (def next-table @{})

  (defn kept [table key make]
    "What TABLE keeps under KEY, made by (MAKE) the first time."
    (let [v (get table key)]
      (if (nil? v)
        (let [made (make)]
          (put table key made)
          made)
        v)))

  (defn ranges [class]
    "The ranges of the break class CLASS under the VM's Unicode generation."
    (kept classes class (fn [] (string/break-ranges class))))

  (defn range-of [class cp]
    "The index of the range of the break class CLASS that holds the code
     point CP, or nil when the class does not hold it."
    (let [rs (ranges class)]
      (var lo 0)
      (var hi (length rs))
      (while (< lo hi)
        (let [mid (bit/shr (+ lo hi) 1)]
          (if (< (get (get rs mid) 1) cp) (assign lo (+ mid 1)) (assign hi mid))))
      (when (and (< lo (length rs)) (<= (get (get rs lo) 0) cp)) lo)))

  (defn ascii []
    "The code points of :ascii, in the order of their choices."
    (kept ascii-table :ascii (fn [] (string/codepoints printable))))

  (defn point [kind draw]
    "A code point of KIND: one choice of :ascii, or a range of the class and
     then a place in the range, whose edges are both ends."
    (if (= kind :ascii)
      (get (ascii) (draw 95))
      (let [rs (ranges kind)
            [lo hi] (get rs (draw (length rs)))]
        (+ lo (draw (+ 1 (- hi lo)) [0 (- hi lo)])))))

  (defn place [kind cp]
    "The choices `point` draws for the code point CP of KIND, or nil when
     KIND does not hold CP."
    (if (= kind :ascii)
      (let [i (find-index (fn [p] (= p cp)) (ascii))]
        (when i [i]))
      (let [r (range-of kind cp)]
        (when r
          [r (- cp (get (get (ranges kind) r) 0))]))))

  (defn joins? [state kind]
    "Whether a code point of KIND joins a cluster in STATE."
    (cond
      (= state :break) false
      (= state :cr) (= kind :lf)
      (contains? controls kind) false
      (= state :prepend) true
      (contains? marks kind) true
      true
        (let [others (get joined state)]
          (if others (contains? others kind) false))))

  (defn mark-of [kind cp]
    "What the mark CP of KIND is to a conjunct: :incb-linker, :incb-extend,
     or KIND when it is neither."
    (cond
      (not (= kind :extend)) kind
      (range-of :incb-linker cp) :incb-linker
      (range-of :incb-extend cp) :incb-extend
      true :extend))

  (defn step [state kind cp]
    "The state after the code point CP of KIND follows STATE."
    (cond
      (contains? marks kind)
        (cond
          (= kind :spacing-mark) :any
          (= state :pict) (if (= kind :zwj) :pict-zwj :pict)
          (or (= state :consonant) (= state :linked))
            (let [mark (mark-of kind cp)]
              (cond
                (= mark :extend) :any
                (= mark :incb-linker) :linked
                true state))
          true :any)
      (= kind :cr) :cr
      (contains? controls kind) :break
      (= kind :prepend) :prepend
      (= kind :l) :l
      (or (= kind :v) (= kind :lv)) :v
      (or (= kind :t) (= kind :lvt)) :t
      (= kind :regional-indicator) (if (= state :ri) :any :ri)
      (= kind :extended-pictographic) :pict
      (= kind :incb-consonant) :consonant
      true :any))

  (defn heads [state]
    "The kinds that start a cluster after STATE, and the weight of each."
    (kept head-table state
          (fn []
            (let [ks (filter (fn [k] (not (joins? state k))) kinds)]
              {:kinds ks :weights (map (fn [k] (get head-weights k)) ks)}))))

  (defn nexts [state]
    "The kinds that join a cluster in STATE, and the weights of a draw among
     a stop and each of them."
    (kept next-table state
          (fn []
            (let [ks (filter (fn [k] (joins? state k)) kinds)
                  favor (get favored state)]
              {:kinds ks
               :weights (concat [32]
                                (map (fn [k]
                                       (if (and favor (contains? favor k)) 16 1))
                                     ks))}))))

  (defn put-point [kind state out draw]
    "Push a code point of KIND onto OUT, and answer the state after it."
    (let [cp (point kind draw)]
      (push out cp)
      (step state kind cp)))

  (defn cluster [tail out draw]
    "Push the code points of one cluster onto OUT: a head that does not join
     the state TAIL, then each code point a draw joins to the cluster. Answer
     the state the cluster leaves."
    (let [h (heads tail)]
      (var state (put-point (get h:kinds (draw h:weights)) tail out draw))
      (var more true)
      (while more
        (let [n (nexts state)
              c (draw n:weights)]
          (if (= c 0)
            (assign more false)
            (assign state (put-point (get n:kinds (- c 1)) state out draw)))))
      state))

  (defn found [ks cp]
    "The first kind of the array KS that holds the code point CP, as [index
     kind place], or nil when none does."
    (each i in (range (length ks))
      (let [where (place (get ks i) cp)]
        (when where
          (break [i (get ks i) where])))))

  (defn parse [cps]
    "The draws of `cluster` that make the code points CPS, cluster after
     cluster from the state :break: [count choices], or nil when no kind
     holds one of CPS. A code point joins the cluster before it when its
     kind joins the state, and starts a cluster when it does not."
    (let [out @[]
          @state :break
          @open false
          @count 0
          @whole true]
      (each cp in cps
        (when whole
          (let [more (when open
                       (found ((nexts state) :kinds) cp))
                at (or more (found ((heads state) :kinds) cp))]
            (if (nil? at)
              (assign whole false)
              (let [[i kind where] at]
                (if more
                  (push out (+ i 1))
                  (begin
                    (when open (push out 0))
                    (assign count (+ count 1))
                    (push out i)))
                (each c in where
                  (push out c))
                (assign state (step state kind cp))
                (assign open true))))))
      (when whole
        (when open (push out 0))
        [count (freeze out)])))

  {:kinds kinds
   :ranges ranges
   :point point
   :joins? joins?
   :step step
   :heads heads
   :cluster cluster
   :found found
   :parse parse})
