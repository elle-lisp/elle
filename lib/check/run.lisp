(elle/epoch 22)
; audited: 2026-12-25
;; `run`, `assert`, `enumerate` and `sample`, each a search over phases of sources.
;; docs/stdlib/check.md
;; docs/stdlib/check/flaky.md
;; docs/stdlib/check/store.md

(fn
  [&named errors settings options store source random walk pairs case search
   shrink explain pace]
  ; ── run and assert ────────────────────────────────────────────────────
  (def shrunk-keys [:failed-in :value :choices :minimal :error :calls])

  (defn run-with [g prop o &opt stored]
    "Run PROP on G's cases under the options O, as `run` does. Unless O gives
     :choices, first replay each choice sequence of STORED, then the case of
     each example of O. Given :deny, G and PROP each run in a fiber that
     withholds it. :origin names the phase the failing case came from:
     :choices, :stored, :example, :enumeration, :pairs or :random."
    (let [caps (o :deny)
          g (if caps (case:withholding caps g) g)
          prop (if caps (case:withholding caps prop) prop)
          phases (if (o :choices)
                   [[:choices
                     (search:replayed (fn [] (source:replay (o :choices))))]]
                   [...(map (fn [[origin cases]] [origin (search:replays cases)])
                            (filter (fn [[_ cases]] (not (empty? cases)))
                                    [[:stored (or stored [])]
                                     [:example (o :example-cases)]]))
                    [:enumeration (search:phase (walk:sources (o :depth)))]
                    [:pairs
                     (search:phase (pairs:sources g (o :seed) (o :pairs)))]
                    [:random
                     (search:phase (random:sources (o :seed) (o :trials))
                                   :trials (o :trials) :skips (o :skips)
                                   :counted true)]])
          found (search:search g prop (map (fn [[_ phase]] phase) phases))
          tally {:cases (found :cases)
                 :skipped (found :skipped)
                 :classes (found :classes)}
          failure (found :failure)]
      (cond
        (found :gave-up)
          (merge tally
                 {:passed false
                  :error (errors:gave-up "run" (found :gave-up) true)})
        (and (nil? failure) (empty? (found :uncovered)))
          (put tally :passed true)
        (nil? failure)
          (merge tally
                 {:passed false :error (errors:uncovered (found :uncovered))})
        true
          (let [s (shrink:shrink g prop failure (o :shrinks))
                again (begin
                        (pace:pause)
                        (case:run-case g prop (source:replay (s :choices))))
                free (explain:free g prop s (o :explain) (o :seed))]
            (merge (from-pairs (map (fn [k] [k (get s k)]) shrunk-keys))
                   (merge tally
                          {:passed false
                           :original (failure :value)
                           :origin (get (get phases (found :phase)) 0)
                           :free free
                           :flaky (not (case:same? again s))}))))))

  (defn run [g prop &keys given]
    "Test PROP on every case at :depth, then on at most :pairs cases that hold
     pairs of edges, then on random cases until :trials of them do not skip,
     both from :seed, and shrink the first case that fails, running at most
     :shrinks candidates. Give up when :skips random cases skip. Given
     :choices, test the one case whose draws answer :choices instead. Given
     :examples, first test the case of each example value. Given :explain, vary
     each part of the shrunk case that many times at random and once to its
     simplest value, and name each part whose value does not matter as :free.
     Replay the shrunk case once more, and report as :flaky whether it was
     another failure or none. Given :deny, run each case's generator and
     property in a fiber that withholds that set of capabilities.
     The defaults are depth 4, 100 trials, as many pairs as trials, the seed
     the setting :seed holds or 0, 10 * trials skips, 1000 shrinks and no
     explanation."
    (run-with g prop (options:options "run" g prop given)))

  (defn check-assert [g prop &keys given]
    "Run PROP as `run` does. Return true when it holds. When `run` gave up,
     raise its :check-gave-up error. When PROP fails, raise :failed-assertion
     naming the shrunk counterexample or what its generator raised, and the
     calls of the functions it made. The message names where the case came
     from: the seed, the pairs of edges and their seed, the depth of the
     enumeration, the replayed choices, a stored case or an example. It ends
     with the shrunk case's choices as :choices takes them, and the error's
     :choices holds them. :explain defaults to 10, and the message prints each
     free part as _. Without :choices, replay first the stored cases of PROP's
     key, then the examples. Before raising, report the shrunk case when it
     came from the flag's seed or the key has stored cases."
    (let [o (options:options "assert" g prop
                             (if (nil? (get given :explain))
                               (put given :explain 10)
                               given))
          key (store:key-of prop)
          stored (if (o :choices) [] (store:cases-for key))
          r (run-with g prop o stored)]
      (cond
        (r :passed) true
        (nil? (r :failed-in)) (error (r :error))
        true
          (let [what (if (= :generator (r :failed-in))
                       (string "check: the generator raises " (r :error))
                       (string "check: the property fails on "
                               (explain:marked (r :value) (r :free))))
                calls (if (empty? (r :calls))
                        ""
                        (string ", and its functions answered " (r :calls)))
                whence (case (r :origin)
                         :choices ", from the replayed choices"
                         :stored ", from a stored case"
                         :example ", from an example"
                         :enumeration
                           (string ", from the enumeration at depth " (o :depth))
                         :pairs
                           (string ", from the pairs of edges at seed "
                                   (o :seed))
                         (string ", from seed " (o :seed)))
                replay (string "; replay it with :choices " (r :choices))]
            (when (and key (not (o :choices))
                       (or (not (empty? stored))
                           (and (nil? (get given :seed))
                                (settings:setting :seed))))
              (store:report key (r :choices)))
            (error (errors:failed-assertion (string what calls whence replay) r
                     (o :seed)))))))

  ; ── enumerate and sample ──────────────────────────────────────────────
  (defn values-of [g phases]
    "The value of each case of G over PHASES, but for each case that skips,
     and what the search says of a phase that gave up, or nil. Raise what G
     raises."
    (let [out @[]
          found (search:search g
                               (fn [v]
                                 (push out v)
                                 true) phases)]
      (when (found :failure)
        (error ((found :failure) :error)))
      [(freeze out) (found :gave-up)]))

  (defn enumerate [g depth]
    "The value of G for every choice sequence whose sum is at most DEPTH, in
     the lexicographic order of the sequences, but for each case that skips.
     Raise :argument-error when G is not a function or DEPTH is not a count."
    (errors:expect-fn "enumerate" "g" g)
    (errors:expect-count "enumerate" "depth" depth)
    (get (values-of g [(search:phase (walk:sources depth))]) 0))

  (defn sample [g &named @seed @count]
    "COUNT values of G drawn from random choices seeded with SEED, drawing past
     each case that skips. Raise :check-gave-up when 10 * COUNT cases skip.
     The defaults are seed 0 and 100 values. Raise :argument-error when G is
     not a function, SEED is not an integer or COUNT is not a count."
    (default seed 0)
    (default count 100)
    (errors:expect-fn "sample" "g" g)
    (errors:expect (int? seed) "sample" ":seed to be an integer" seed)
    (errors:expect-count "sample" ":count" count)
    (let [[out gave-up] (values-of g
                                   [(search:phase (random:sources seed count)
                                      :trials count :skips (* 10 count))])]
      (when gave-up (error (errors:gave-up "sample" gave-up false)))
      out))

  {:run run :assert check-assert :enumerate enumerate :sample sample})
