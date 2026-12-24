(elle/epoch 22)
; audited: 2026-12-23
;; The generators of std/check, each a function of `draw` that builds its value from its choices, and `assume`.
;; docs/stdlib/check.md
;; docs/stdlib/check/functions.md
;; docs/stdlib/check/overview.md
;;
;; Choice 0 is the simplest answer to every draw, so each generator makes its
;; simplest value from choice 0, and a smaller choice makes a simpler value.
;; Each generator carries the way back that back.lisp holds for it, as the
;; :Reflect trait of reflect.lisp.

(fn [&named errors source reflect back]
  (signal :check/skip)

  (defn constant [v]
    "A generator of V alone. It draws nothing."
    (reflect:part (fn [draw] v) [] (back:constant v)))

  (defn bool []
    "A generator of false, from choice 0, and true."
    (reflect:part (fn [draw] (= 1 (draw 2))) [] (back:bool)))

  (defn int-of-choice [lo hi c]
    "The integer from LO to HI that choice C names. Choice 0 names the integer
     nearest 0. A range across 0 then alternates, a positive value before its
     negative, and runs on up the longer side once the shorter one ends."
    (cond
      (>= lo 0) (+ lo c)
      (<= hi 0) (- hi c)
      true
        (let [shorter (if (< hi (- lo)) hi (- lo))]
          (cond
            (<= c (* 2 shorter))
              (if (odd? c) (+ (bit/shr c 1) 1) (- (bit/shr c 1)))
            (> hi (- lo)) (- c shorter)
            true (- shorter c)))))

  (defn int [lo hi]
    "A generator of an integer from LO to HI, both included. Its edges are LO,
     HI, and 0 when the range holds 0, as choices in increasing order."
    (errors:expect (and (int? lo) (int? hi) (<= lo hi)) "int"
                   "two integers lo <= hi" (string lo " and " hi))
    (let [bound (+ (- hi lo) 1)]
      (unless (and (<= 1 bound) (<= bound source:limit))
        (errors:argument-error (string "int: the range from " lo " to " hi
                                       " holds more than 2^62 integers")))
      (let [ends (if (and (< lo 0) (< 0 hi)) [lo hi 0] [lo hi])
            edges (sort (map (fn [v] (back:choice-of-int lo hi v)) ends))]
        (reflect:part (fn [draw]
                        (int-of-choice lo hi (draw bound edges :number))) []
                      (back:int lo hi)))))

  (defn element [xs]
    "A generator of an element of the array XS, the first from choice 0."
    (errors:expect (and (array? xs) (not (empty? xs))) "element"
                   "a non-empty array" xs)
    (reflect:part (fn [draw] (get xs (draw (length xs)))) [] (back:element xs)))

  (defn one-of [gens &named weights]
    "A generator of a value of one generator in the array GENS. It draws the
     index of the generator first, so choice 0 picks the first. Given
     WEIGHTS, one for each generator, a random draw picks by them."
    (errors:expect (and (array? gens) (not (empty? gens)) (all? fn? gens))
                   "one-of" "a non-empty array of generators" gens)
    (unless (nil? weights)
      (errors:expect (and (array? weights) (= (length weights) (length gens)))
                     "one-of"
                     ":weights to be an array of one weight for each generator"
                     weights)
      (source:weighted "one-of" ":weights" weights))
    (let [pick (or weights (length gens))]
      (reflect:part (fn [draw] (source:invoke (get gens (draw pick)) draw)) gens
                    (back:one-of gens))))

  (defn array-of [g most &named @min]
    "A generator of an array of MIN to MOST values of G; MIN is 0 by default.
     It draws the array as (draw G MIN MOST), so the shrinker can delete one
     element."
    (default min 0)
    (errors:expect-fn "array-of" "g" g)
    (errors:expect-sizes "array-of" min most)
    (reflect:part (fn [draw] (draw g min most)) [g] (back:array-of g min most)))

  (defn tuple [& gens]
    "A generator of an array of one value of each generator, drawn in order."
    (each g in gens
      (errors:expect-fn "tuple" "each generator" g))
    (let [parts (apply array gens)]
      (reflect:part (fn [draw]
                      (let [out @[]]
                        (each g in parts
                          (push out (source:invoke g draw)))
                        (freeze out))) parts (back:tuple parts))))

  (defn through [what bare forward make f g from]
    "FORWARD, the generator that WHAT built from F and G. Given FROM, its way
     back is (MAKE F G FROM). Without FROM it has none, and BARE names it."
    (if (nil? from)
      (reflect:lacking forward bare)
      (begin
        (errors:expect-fn what ":from" from)
        (reflect:part forward [g] (make f g from)))))

  (defn map-of [f g &named from]
    "A generator of (F v) for each value v of G. FROM, when given, is a
     function of a value that answers the v that F maps to it."
    (errors:expect-fn "map" "f" f)
    (errors:expect-fn "map" "g" g)
    (through "map" "a map without :from" (fn [draw] (f (source:invoke g draw)))
             back:map f g from))

  (defn bind [g f &named from]
    "A generator of a value of the generator (F v), for each value v of G. A
     case whose F returns a value that is not a function raises
     :argument-error. FROM, when given, is a function of a value that answers
     the v whose generator made it."
    (errors:expect-fn "bind" "g" g)
    (errors:expect-fn "bind" "f" f)
    (through "bind" "a bind without :from"
             (fn [draw]
               (let [h (f (source:invoke g draw))]
                 (unless (fn? h)
                   (errors:argument-error
                     (string "bind: expected f to return a function, got " h)))
                 (source:invoke h draw))) back:bind f g from))

  (defn assume [ok]
    "True when OK is true. When OK is false or nil, skip the case: emit the
     signal :check/skip, which tells the case that it skips, and raise the
     error :check/skip when the case resumes, so the code around it cleans up."
    (unless ok
      (emit :check/skip nil)
      (errors:skip))
    true)

  (defn filter-of [pred g]
    "A generator of each value v of G for which (PRED v) holds. A value PRED
     rejects skips the case, so the filter never draws again."
    (errors:expect-fn "filter" "pred" pred)
    (errors:expect-fn "filter" "g" g)
    (reflect:part (fn [draw]
                    (let [v (source:invoke g draw)]
                      (assume (pred v))
                      v)) [g] (back:filter pred g)))

  (defn function-of [g]
    "A generator of a function of any arguments that answers a value of G on
     each call, drawn with the DRAW of the case that made it. The function
     opens its log of calls in the record of DRAW's source, and pushes [args
     answer] onto that log at each call. A function made with a draw no source
     made keeps no log."
    (errors:expect-fn "function" "g" g)
    (reflect:lacking (fn [draw]
                       (let [calls (source:log-of draw)]
                         (fn [& args]
                           (let [answer (source:invoke g draw)]
                             (when calls
                               (push calls [(apply array args) answer]))
                             answer)))) "check:function"))

  {:int-of-choice int-of-choice
   :constant constant
   :bool bool
   :int int
   :element element
   :one-of one-of
   :array-of array-of
   :tuple tuple
   :map map-of
   :bind bind
   :filter filter-of
   :function function-of
   :assume assume})
