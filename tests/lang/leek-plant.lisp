(elle/epoch 22)
; audited: 2026-12-02
; Planting writes a deleted, a doubled and an early free at each Release that freed a region, and leek gives each plant its verdict.
; src/leek/plant.md
;
; The counter-factuals: a planting that took one region for each Release
; would answer two plants for `again-twin`, whose Release frees a region on
; each of two passes. One that wrote the early free after the step that reads
; its register would answer the clean unit, and the law would name that plant.
; One that planted an early free at every Release would answer six plants for
; `again-twin`, whose Release follows no read. One that planted at a Release
; of an immediate would answer plants for `frees-nothing`. A law that ignored
; its limit would name no plant under a limit of one step, and one that ran a
; unit with a verdict of its own would answer for `leaks`. A law that held
; each deleted free to :unreached would name the deleted free of `handed`.

(def {:array-of array-of
      :function function
      :leek leek
      :length-of length-of
      :make-block make-block
      :release release
      :ret ret} ((import "./leek/helpers")))
(def {:clean-units clean-units} ((import "./leek/clean")))
(def {:handed handed} ((import "./leek/fibers")))
(def {:again-twin again-twin
      :dropped-twin dropped-twin
      :frees-nothing frees-nothing} ((import "./leek/units")))
(def {:plants plants :unmet unmet} ((import "../../src/leek/plant")))

(defn instrs-of [plant]
  "The instructions of the first block of the entry function of PLANT's unit."
  (get (get (get (get (get plant :unit) 0) :blocks) 0) :instrs))

; dropped-twin makes x at 0, reads it at 1, and frees it at 2.
(def found (plants [dropped-twin] (leek [dropped-twin])))
(defn plant-of [fault]
  "The plant of FAULT among those of dropped-twin."
  (first (filter (fn [p] (= fault (get p :fault))) found)))

(assert (= 3 (length found)) "a Release that freed one region has three plants")

(assert (= [(array-of 0 []) (length-of 1 0)] (instrs-of (plant-of :deleted)))
        "a deleted free: the unit without the Release")
(assert (= {:verdict :unreached :region 0} (get (plant-of :deleted) :expect))
        "a deleted free expects its region unreached")

(assert (= [(array-of 0 []) (length-of 1 0) (release 0) (release 0)]
           (instrs-of (plant-of :doubled)))
        "a doubled free: the Release written twice")
(assert (= {:verdict :twice :at [nil 3] :region 0 :freed [nil 2]}
           (get (plant-of :doubled) :expect))
        "a doubled free expects :twice at the second Release")

(assert (= [(array-of 0 []) (release 0) (length-of 1 0)]
           (instrs-of (plant-of :early)))
        "an early free: the Release before the last read of its register")
(assert (= {:verdict :stale :at [nil 2] :reg 0} (get (plant-of :early) :expect))
        "an early free expects :stale at that read")

; again-twin's Release follows no read of its register, and frees a region on
; each of two passes.
(def looped (plants [again-twin] (leek [again-twin])))
(assert (= (sort [:deleted :deleted :doubled :doubled])
           (sort (->array (map (fn [p] (get p :fault)) looped))))
        "a plant for each region the Release freed, and no early free")
(assert (= [0 1]
           (sort (->array (map (fn [p] (get (get p :expect) :region))
                               (filter (fn [p] (= :deleted (get p :fault)))
                                       looped)))))
        "the deleted free expects each of its regions")

(assert (empty? (plants [frees-nothing] (leek [frees-nothing])))
        "a Release that freed nothing has no plant")

; handed's child frees x, which its fiber owns, and the free of f would free
; x where the child does not.
(assert (any? (fn [p] (= {:verdict :unreached :region 2} (get p :expect)))
              (plants handed (leek handed)))
        "the child's Release in handed has a deleted free")
(assert (empty? (unmet handed [] 10000))
        "a deleted free whose region a later free frees meets the law")

(def @faults @||)
(each [name unit args] in clean-units
  (each plant in (plants unit (leek unit args))
    (put faults (get plant :fault)))
  (assert (empty? (unmet unit args 10000))
          (string name ": leek gives each plant its verdict")))
(assert (= |:deleted :doubled :early| (freeze faults))
        "the clean units hold a plant of each fault")

(assert (= 3 (length (unmet [dropped-twin] [] 1)))
        "a plant that runs past the limit breaks the law")

; leaks never frees its array, so it is not clean.
(def leaks (function [(make-block 0 [(array-of 0 []) (length-of 1 0)] (ret 1))]))
(def [ran? why] (protect (unmet [leaks] [] 100)))
(assert (= [false :leek :not-clean] [ran? (get why :error) (get why :reason)])
        "a unit that is not clean has no law to break")

(println "leek-plant: ok")
