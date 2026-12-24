(elle/epoch 22)
; audited: 2026-12-24
;; The options `run` and `assert` take: each default, the checks that refuse a bad option, and the case of each example.
;; docs/stdlib/check/arguments.md
;; docs/stdlib/check/examples.md
;; docs/stdlib/check/fence.md

(fn [&named errors reflect settings]
  (def defaults {:depth 4 :trials 100 :shrinks 1000 :explain 0})
  (def known
    |:depth :pairs :trials :seed :skips :shrinks :choices :examples :explain
     :deny|)

  (defn deny? [v]
    "Whether V is a set that fiber/new takes as its :deny."
    (and (set? v) (get (protect (fiber/new (fn [] nil) v :deny v)) 0)))

  (defn case-of [what g v]
    "The choices of the case of G whose value is the example V. Raise
     :argument-error, in the name of WHAT, when G makes no such value."
    (let [choices (reflect:reflect g v)]
      (errors:expect choices what "each example to be a value g makes" v)
      choices))

  (defn options [what g prop given]
    "The options GIVEN to WHAT, each one GIVEN lacks or holds as nil at its
     default. :seed defaults to the seed the setting :seed holds, or 0 when it
     holds nil, and a :seed in GIVEN reads no setting. :pairs defaults to
     :trials, :skips to 10 * :trials, and :choices and :deny to nil.
     :example-cases holds the choices of the case of each value of :examples.
     Raise :argument-error when the generator G or the property PROP is not a
     function, for an option WHAT does not take, for a bad value, or for an
     example G does not reflect to a case."
    (errors:expect-fn what "g" g)
    (errors:expect-fn what "prop" prop)
    (each k in (keys given)
      (unless (contains? known k)
        (errors:argument-error (string what ": unknown option " k
                                       ", valid options are " known))))
    (let [chosen (from-pairs (filter (fn [[_ v]] (not (nil? v))) (pairs given)))
          seed (if (nil? (get chosen :seed))
                 (or (settings:setting :seed) 0)
                 (chosen :seed))
          o (put (merge defaults chosen) :seed seed)]
      (errors:expect (or (nil? (o :choices))
                         (and (array? (o :choices))
                              (all? errors:count? (o :choices)))) what
                     ":choices to be an array of integers of 0 or more"
                     (o :choices))
      (errors:expect (or (nil? (o :examples)) (array? (o :examples))) what
                     ":examples to be an array" (o :examples))
      (errors:expect (int? (o :seed)) what ":seed to be an integer" (o :seed))
      (errors:expect (or (nil? (o :deny)) (deny? (o :deny))) what
                     ":deny to be a set that fiber/new takes as its :deny"
                     (o :deny))
      ; Only :pairs and :skips can be nil here. Their defaults come from
      ; :trials, so this checks it first.
      (each k in [:depth :pairs :trials :shrinks :explain :skips]
        (unless (nil? (o k)) (errors:expect-count what (string ":" k) (o k))))
      (put (merge {:pairs (o :trials) :skips (* 10 (o :trials))} o)
           :example-cases (map (fn [v] (case-of what g v)) (or (o :examples) [])))))

  {:options options})
