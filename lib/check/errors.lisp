(elle/epoch 22)
; audited: 2026-12-21
;; The errors std/check raises, each built by one constructor, and the checks of an argument that raise :argument-error.
;; docs/stdlib/check.md
;; docs/stdlib/check/overview.md

(fn []
  (defn argument-error [message]
    "Raise :argument-error with MESSAGE."
    (error {:error :argument-error :message message}))

  (defn expect [ok what expected got]
    "Raise :argument-error unless OK, with the message that WHAT expected
     EXPECTED and got GOT."
    (unless ok
      (argument-error (string what ": expected " expected ", got " got))))

  (defn count? [v]
    "Whether V is an integer of 0 or more."
    (and (int? v) (<= 0 v)))

  (defn expect-count [what name v]
    "Raise :argument-error unless V, the argument NAME of WHAT, is a count.
     The message is built only when the check fails."
    (unless (count? v)
      (argument-error (string what ": expected " name
                              " to be an integer of 0 or more, got " v))))

  (defn expect-sizes [what min most]
    "Raise :argument-error unless MIN and MOST, the sizes WHAT takes, are
     integers with 0 <= MIN <= MOST."
    (expect (and (int? min) (int? most) (<= 0 min) (<= min most)) what
            "0 <= min <= max" (string min " and " most)))

  (defn expect-fn [what name v]
    "Raise :argument-error unless V, the argument NAME of WHAT, is a function.
     The message is built only when the check fails."
    (unless (fn? v)
      (argument-error (string what ": expected " name " to be a function, got "
                              v))))

  (defn skip []
    "Raise :check/skip, the error that tears down the code of a case after
     it signalled :check/skip."
    (error {:error :check/skip :message "check: the case skips"}))

  (defn gave-up [what n]
    "The :check-gave-up error of WHAT, which gave up when N cases skipped."
    {:error :check-gave-up
     :message (string "check: " n " cases skipped, so " what " gave up")})

  (defn uncovered [unmet]
    "The :check-uncovered error of a run that did not meet the covers UNMET,
     each a struct of a :class, its :share, its :count and the counted
     :cases."
    {:error :check-uncovered
     :message (string "check: "
                      (string/join (map (fn [u]
                                          (string "the class :" (u :class)
                                            " holds " (u :count) " of "
                                            (u :cases)
                                            " random cases, and its cover needs "
                                            (u :share) " in 100")) unmet) "; "))
     :uncovered unmet})

  (defn failed-assertion [message r seed]
    "The :failed-assertion error with MESSAGE, for the result R of a run from
     SEED."
    {:error :failed-assertion
     :message message
     :value (r :value)
     :seed seed
     :choices (r :choices)
     :origin (r :origin)})

  {:argument-error argument-error
   :expect expect
   :count? count?
   :expect-count expect-count
   :expect-sizes expect-sizes
   :expect-fn expect-fn
   :skip skip
   :gave-up gave-up
   :uncovered uncovered
   :failed-assertion failed-assertion})
