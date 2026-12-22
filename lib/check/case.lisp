(elle/epoch 22)
; audited: 2026-12-21
;; A case: the value a generator makes from one source, and whether the property passes, fails or skips on it.
;; docs/stdlib/check.md
;; docs/stdlib/check/failure.md
;; docs/stdlib/check/flaky.md
;;
;; A case is a struct: the `:value` the generator made, `:skipped`,
;; `:failed-in`, which is `:generator`, `:property` or nil, the `:error` the
;; case raised, `:kind`, which `same?` compares, `:marks`, what each
;; :check/class signal of the case carried, or nil, `:choices`, the choice of
;; each draw, `:record`, the source's record, and `:calls`, the log of each
;; function the case made. A failing case also keeps the generator call spans
;; as `:spans`. A case whose generator raised has no value.

(fn []
  (defn finish [thunk]
    "Run THUNK in a fiber that catches :check/skip, :check/class and :error,
     and resume it after each of the two signals until it ends. [skipped?
     returned? v marks]: whether it
     signalled :check/skip, whether it returned, what it returned or raised,
     and what each :check/class signal carried, or nil when it sent none."
    (let [f (fiber/new thunk |:check/skip :check/class :error|)
          @v (fiber/resume f)
          @skipped false
          @marks nil]
      (while (fiber/signaled? f |:check/skip :check/class|)
        (if (fiber/signaled? f :check/class)
          (assign marks (concat (or marks []) [v]))
          (assign skipped true))
        (assign v (fiber/resume f)))
      [skipped (= :dead (fiber/status f)) v marks]))

  (defn kind [failed-in raised? err]
    "What a case that failed in FAILED-IN shares with each case that is the
     same failure, or nil when FAILED-IN is nil. RAISED? says whether the
     case raised ERR. A message can hold the value of the case, so the kind
     of an error struct holds its keywords alone, and the form of a failed
     assertion."
    (cond
      (nil? failed-in) nil
      (not raised?) [failed-in]
      (and (struct? err) (get err :error))
        [failed-in (get err :error) (get err :reason)
         (when (= :failed-assertion (get err :error)) (get err :syntax))]
      true [failed-in (type-of err)]))

  (defn same? [a b]
    "Whether the cases A and B both fail, and are the same failure."
    (and (not (nil? (a :kind))) (= (a :kind) (b :kind))))

  (defn run-case [g prop src]
    "Make a value of G from SRC and test PROP on it. A case skips when G or
     PROP signals :check/skip, whatever it does after. Else it fails in the
     generator when G raises, and in the property when PROP returns false or
     nil, or raises. :calls holds the log of each function made with SRC's
     draw, as it stood when the case ended."
    (let* [[gen-skipped made? v gen-marks] (finish (fn [] ((src :generate) g)))
           made? (and made? (not gen-skipped))
           [prop-skipped held? result prop-marks] (if made?
                                                    (finish (fn [] (prop v)))
                                                    [false true true nil])
           skipped (or gen-skipped prop-skipped)
           record ((src :record))
           failed-in (cond
                       skipped nil
                       (not made?) :generator
                       (or (not held?) (not result)) :property)
           raised? (and failed-in (or (not made?) (not held?)))
           err (cond
                 (not raised?) nil
                 made? result
                 true v)]
      {:value (if made? v nil)
       :skipped skipped
       :failed-in failed-in
       :spans (when failed-in ((src :spans)))
       :error err
       :kind (kind failed-in raised? err)
       :marks (if (and gen-marks prop-marks)
                (concat gen-marks prop-marks)
                (or gen-marks prop-marks))
       :choices (record :choices)
       :record record
       :calls (record :calls)}))

  (defn withholding [caps f]
    "F, a function of one argument, run in a fiber that withholds the
     capabilities of the set CAPS. A call that needs one does not run, and
     its :capability-denied error is raised in F's place. Every other signal
     passes through to the case, :check/skip and errors among them."
    (fn [x]
      (let [inner (fiber/new (fn [] (f x)) caps :deny caps)
            v (fiber/resume inner)]
        (if (= :dead (fiber/status inner)) v (error v)))))

  {:run-case run-case :same? same? :withholding withholding})
