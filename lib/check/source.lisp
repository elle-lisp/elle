(elle/epoch 22)
; audited: 2026-12-23
;; The recording source behind `draw`: it takes each draw's choice from a chooser, and records every draw and call.
;; docs/stdlib/check.md
;; docs/stdlib/check/overview.md
;; docs/stdlib/check/explain.md
;;
;; A source is a struct. `:draw` answers a draw, and `:record` returns what
;; its draws recorded so far as a struct of arrays, with an entry per draw.
;; `:bounds` holds each draw's bound and `:choices` its choice. `:elements`
;; holds, for the draw that chose the length of a repeated draw, the
;; `[first end]` of each element: the index of its first draw and of the
;; first draw after it. It holds nil for any other draw. `:calls` holds the
;; log of each generated function. `:spans` answers [first end] for each
;; completed generator call that drew, and names no generator: a generator can
;; hold a function that holds this source's draw.

(fn [&named errors]
  (def limit (bit/shl 1 62))

  (defn check-bound [n]
    "N, when it is a bound a draw takes: an integer from 1 to 2^62. Raise
     otherwise."
    (unless (and (int? n) (<= 1 n) (<= n limit))
      (errors:argument-error (string "draw: expected an integer from 1 to 2^62, got "
                                     n)))
    n)

  (defn check-edges [n edges]
    "Raise unless EDGES is nil or an array of choices from 0 to N less one."
    (unless (or (nil? edges)
                (and (array? edges)
                     (all? (fn [c] (and (int? c) (<= 0 c) (< c n))) edges)))
      (errors:argument-error (string "draw: expected edges to be an array of choices "
                                     "from 0 to " (- n 1) ", got " edges))))

  (defn weighted [what name ws]
    "The bias of a draw that names the weights WS: a struct of the :weights
     and of their sum as :total. Raise unless WS is an array, not empty, of
     integers of 1 or more that sum to at most 2^62. The message says that
     WHAT expected NAME."
    (let [total (and (array? ws) (not (empty? ws))
                     (fold (fn [sum w]
                             (and sum (int? w) (<= 1 w) (<= w (- limit sum))
                                  (+ sum w))) 0 ws))]
      (unless total
        (errors:argument-error (string what ": expected " name
                                       " to be an array, not empty, of "
                                       "integers of 1 or more that sum to at most 2^62, got "
                                       ws)))
      {:weights ws :total total}))

  (defn recording [choose &named watch]
    "A source whose draws take their choices from CHOOSE, a function of a
     draw's bound and bias that answers a choice from 0 to the bound less
     one, and record every draw. WATCH, when given, is a struct of two
     functions: (:enter at) as a generator call starts at draw AT, and
     (:leave token at) as it returns at draw AT, with what :enter answered."
    (def columns {:bounds @[] :choices @[] :elements @[] :calls @[] :spans @[]})
    (defn draw-one [n bias]
      "A choice from 0 to N less one, recorded as a draw. BIAS is nil, the
       draw's edges, the weights it names, :length for the length of a
       repeated draw, or a struct of a number draw's edges as :number. The
       caller checks N and BIAS."
      (let [c (choose n bias)]
        (push columns:bounds n)
        (push columns:choices c)
        (push columns:elements nil)
        c))
    (defn record []
      "What the draws recorded so far, and each log of calls as it stands."
      {:bounds (freeze columns:bounds)
       :choices (freeze columns:choices)
       :elements (freeze columns:elements)
       :calls (freeze (map freeze columns:calls))})
    (defn generate [g draw]
      (let [start (length columns:choices)
            token (when watch ((watch :enter) start))
            value (g draw)
            end (length columns:choices)]
        (when watch ((watch :leave) token end))
        (when (< start end) (push columns:spans [start end]))
        value))
    (def check-traits
      {:Check {:generate generate
               :log (fn [_]
                      (let [calls @[]]
                        (push columns:calls calls)
                        calls))}})
    ; Pass the factory explicitly so the draw never captures itself.
    (defn make-draw [make]
      (with-traits (fn [n &opt lo hi]
                     "A choice from 0 to N less one, where LO, when given,
                      holds the draw's edges. When HI is :number, the choice
                      names a number. An array N holds weights, and the
                      choice is an index of it. Given any other HI, draw an
                      array of LO to HI values of the generator N, and record
                      the draws of each element."
                     (cond
                       (array? n)
                         (draw-one (length n) (weighted "draw" "weights" n))
                       (nil? hi)
                         (begin
                           (check-edges (check-bound n) lo)
                           (draw-one n lo))
                       (= hi :number)
                         (begin
                           (check-edges (check-bound n) lo)
                           (draw-one n {:number lo}))
                       true
                         (begin
                           (errors:expect-fn "draw" "g" n)
                           (unless (and (int? lo) (int? hi) (<= 0 lo) (<= lo hi))
                             (errors:argument-error
                               (string "draw: expected 0 <= lo <= hi, got " lo
                                       " and " hi)))
                           (let [at (length columns:choices)
                                 span (check-bound (+ (- hi lo) 1))
                                 size (+ lo (draw-one span :length))
                                 elements @[]
                                 values @[]
                                 draw (make make)]
                             (repeat size
                               (let [start (length columns:choices)]
                                 (push values (generate n draw))
                                 (push elements [start (length columns:choices)])))
                             (put columns:elements at (freeze elements))
                             (freeze values))))) check-traits))
    (let [draw (make-draw make-draw)]
      {:draw draw
       :record record
       :generate (fn [g] (generate g draw))
       :spans (fn [] (freeze columns:spans))}))

  (defn replay [choices]
    "A source whose draws answer the choices of CHOICES in order. A choice at
     or past its draw's bound answers 0, and so does each draw past the end
     of CHOICES. It ignores the draw's bias."
    (var i 0)
    (recording (fn [n _]
                 (let [c (if (< i (length choices)) (get choices i) 0)]
                   (assign i (+ i 1))
                   (if (< c n) c 0)))))

  (defn splice [choices spans [start end] choose]
    "A replay of CHOICES whose generator call at the span [START END] of
     SPANS answers each draw from CHOOSE, and whose draws after that call
     answer the choices from END on. Of the calls that start at draw START,
     the call is the one with as many around it as SPANS has spans from START
     past END. A call that returns before it draws is not counted."
    (let [rank (+ 1
                  (length (filter (fn [[s e]] (and (= s start) (> e end))) spans)))
          @mode :before
          @i 0
          @resume end
          @entered 0]
      (defn replayed [at]
        (if (< at (length choices)) (get choices at) 0))
      (recording (fn [n bias]
                   (let [c (cond
                             (= mode :inside) (choose n bias)
                             (= mode :after)
                               (let [c (replayed resume)]
                                 (assign resume (+ resume 1))
                                 c)
                             true (replayed i))]
                     (assign i (+ i 1))
                     (if (< c n) c 0)))
                 :watch {:enter (fn [at]
                                  (when (and (= mode :before) (= at start))
                                    (assign entered (+ entered 1))
                                    (when (= entered rank) (assign mode :inside))
                                    entered))
                         :leave (fn [token at]
                                  (cond
                                    (nil? token) nil
                                    (= at start)
                                      (begin
                                        (assign entered (- entered 1))
                                        (when (= token rank)
                                          (assign mode :before)))
                                    (= token rank) (assign mode :after)))})))

  (defn invoke [g draw]
    "Call G with DRAW and record its span when DRAW belongs to a source."
    (let [protocol (get (or (traits draw) {}) :Check)
          generate (when protocol (get protocol :generate))]
      (if generate (generate g draw) (g draw))))

  (defn log-of [draw]
    "A new log of calls in the record of the source whose draw is DRAW, or
     nil when DRAW carries no :Check trait."
    (let [protocol (get (or (traits draw) {}) :Check)]
      (when protocol ((protocol :log) draw))))

  (defn draw-count [record]
    "How many draws RECORD holds."
    (length (record :choices)))

  (defn draw-at [record i]
    "Draw I of RECORD, as a struct of its fields: :bound, :choice and
     :elements."
    {:bound (get (record :bounds) i)
     :choice (get (record :choices) i)
     :elements (get (record :elements) i)})

  {:limit limit
   :weighted weighted
   :recording recording
   :replay replay
   :splice splice
   :invoke invoke
   :log-of log-of
   :draw-count draw-count
   :draw-at draw-at})
