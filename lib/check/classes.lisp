(elle/epoch 22)
; audited: 2026-12-21
;; The classes of cases: classify and cover, the count of each class over a search, and each cover a search does not meet.
;; docs/stdlib/check/classes.md
;; docs/stdlib/check/arguments.md
;; docs/stdlib/check/overview.md
;;
;; A mark is what one :check/class signal carries: [class share in?]. SHARE
;; is nil for a classify, and IN? says whether the case is in the class.

(fn [&named errors]
  (signal :check/class)

  ; ── what a case calls ─────────────────────────────────────────────────
  (defn mark [what share ok class]
    "Tell the case whether it is in CLASS, which OK decides, and that a cover
     asks SHARE of CLASS when SHARE is not nil. Whether OK is true. The call
     WHAT raises :argument-error unless CLASS is a keyword."
    (errors:expect (keyword? class) what "the class to be a keyword" class)
    (let [in (if ok true false)]
      (when (or in share) (emit :check/class [class share in]))
      in))

  (defn classify [ok class]
    "Put the case in CLASS, a keyword, when OK is true. Whether OK is true."
    (mark "classify" nil ok class))

  (defn cover [share ok class]
    "Put the case in CLASS as classify does, and require that SHARE in a
     hundred of the counted cases are in it. SHARE is a number from 0 to
     100. Whether OK is true."
    (errors:expect (and (number? share) (<= 0 share 100)) "cover"
                   "the share to be a number from 0 to 100" share)
    (mark "cover" share ok class))

  ; ── what a search keeps ───────────────────────────────────────────────
  (defn tally []
    "An empty tally: the count of each class, and the largest share a cover
     asked of each class."
    @{:counts @{} :needs @{}})

  (defn add [t marks]
    "Count the case that made MARKS in each class it is in, once, and keep
     the share of each cover it named."
    (let [counts (t :counts)
          needs (t :needs)]
      (each class in (distinct (map (fn [[class _ in?]] (when in? class)) marks))
        (when class
          (put counts class (+ 1 (get counts class 0)))))
      (each [class share _] in marks
        (when (and share (> share (get needs class 0))) (put needs class share)))))

  (defn counts [t]
    "The count of each class of T, as a struct."
    (freeze (t :counts)))

  (defn unmet [t cases]
    "One struct for each class of T whose count is under its share of CASES
     counted cases, in the order of the class names: its :class, its :share,
     its :count, and CASES as :cases."
    (let [counts (t :counts)
          needs (t :needs)
          short? (fn [class]
                   (< (* 100 (get counts class 0)) (* (get needs class) cases)))]
      [...(map (fn [class]
                 {:class class
                  :share (get needs class)
                  :count (get counts class 0)
                  :cases cases}) (filter short? (sort-by string (keys needs))))]))

  {:classify classify
   :cover cover
   :tally tally
   :add add
   :counts counts
   :unmet unmet})
