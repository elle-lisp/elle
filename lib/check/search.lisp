(elle/epoch 22)
; audited: 2026-12-25
;; The search over phases of sources: a phase, the phases of a replay, and the loop that tests each case of each phase.
;; docs/stdlib/check.md
;; docs/stdlib/check/overview.md
;; docs/stdlib/check/time.md

(fn [&named source case classes pace]
  (defn phase [next &named trials skips counted]
    "A phase of a search. NEXT is a function of the case before, nil for the
     first, that answers the source of the next case, or nil when the phase
     ends. The phase also ends once TRIALS cases pass, and gives up once
     SKIPS cases skip. Nil sets no bound. The search tallies the classes of
     each case a COUNTED phase passes."
    {:next next :trials trials :skips skips :counted counted})

  (defn replayed [make]
    "The phase of the one case the source MAKE answers makes."
    (phase (fn [previous] (when (nil? previous) (make)))))

  (defn replays [cases]
    "The phase of one replayed case for each choice sequence of CASES, in
     order."
    (var i 0)
    (phase (fn [_]
             (when (< i (length cases))
               (assign i (+ i 1))
               (source:replay (get cases (- i 1)))))))

  (defn search [g prop phases]
    "Test PROP on the cases of each phase in turn, with a yield before each
     phase, until a case fails or a phase gives up. A struct: the failing
     case as :failure, the index of its phase as :phase, how many :cases
     passed or failed, how many :skipped, as :gave-up the :skips, the cases
     that :passed and the :trials of the phase that gave up, as :classes the
     count of each class over the cases a counted phase passed, and as
     :uncovered each cover those cases do not meet."
    (var cases 0)
    (var skipped 0)
    (var failure nil)
    (var failed-at nil)
    (var gave-up nil)
    (var at 0)
    (var counted 0)
    (def tally (classes:tally))
    (each p in phases
      (when (and (nil? failure) (nil? gave-up)) (pace:pause))
      (let [@previous nil
            @held 0
            @skips 0
            @done false]
        (while (and (not done) (nil? failure) (nil? gave-up))
          (let [src (unless (and (p :trials) (>= held (p :trials)))
                      ((p :next) previous))]
            (if (nil? src)
              (assign done true)
              (let [c (case:run-case g prop src)]
                (assign previous c)
                (if (c :skipped)
                  (begin
                    (assign skipped (+ skipped 1))
                    (assign skips (+ skips 1))
                    (when (and (p :skips) (>= skips (p :skips)))
                      (assign
                        gave-up
                        {:skips skips :passed held :trials (p :trials)})))
                  (begin
                    (assign cases (+ cases 1))
                    (if (c :failed-in)
                      (begin
                        (assign failure c)
                        (assign failed-at at))
                      (begin
                        (assign held (+ held 1))
                        (when (p :counted)
                          (assign counted (+ counted 1))
                          (when (c :marks) (classes:add tally (c :marks))))))))))))
        (assign at (+ at 1))))
    {:failure failure
     :phase failed-at
     :cases cases
     :skipped skipped
     :gave-up gave-up
     :classes (classes:counts tally)
     :uncovered (classes:unmet tally counted)})

  {:phase phase :replayed replayed :replays replays :search search})
