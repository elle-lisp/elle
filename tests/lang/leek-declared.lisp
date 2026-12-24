(elle/epoch 22)
; audited: 2026-12-24
; Leek runs each native that declares a :spec, but for the natives of a fiber, and finds that each of those calls fits.
; src/leek/natives.md
;
; The counter-factuals: a check that let a fresh result hold a :returned
; argument alone would stop `grown` and `appended`, and one that let it hold
; a stored argument alone would stop five of the rows. A check that refused an
; immediate a stored parameter hands over would stop `grown` and `cyclic`. A
; check that knew a copy by its contents would take the frozen array of
; `frozen-twin` for the array it copies. A row less than the declarations, or
; a name more, fails one of the last two assertions.

(def {:expect-run expect-run :run-of run-of} ((import "./leek/helpers")))
(def {:appended appended :head-twin head-twin :listed listed :paired paired}
  ((import "./leek/declared")))
(def {:cyclic cyclic} ((import "./leek/deep")))
(def {:byted byted :fused fused :set-made set-made :stringed stringed}
  ((import "./leek/shapes")))
(def {:keyed keyed} ((import "./leek/structs")))
(def {:frozen-twin frozen-twin
      :grown grown
      :inserted inserted
      :stored-twin stored-twin
      :thawed-twin thawed-twin} ((import "./leek/natives")))

(def natives (compile/primitives))

(defn loads? [unit name]
  "Whether a ValueConst of the entry function of UNIT loads the native NAME."
  (def f (get (first (filter (fn [e] (= name (get e :name))) natives)) :fn))
  (any? (fn [i]
          (and (= :value-const (get i :kind)) (%identical? f (get i :value))))
        (mapcat (fn [b] (get b :instrs)) (get (get unit 0) :blocks))))

; A native that declares a :spec, a clean unit that calls it, and the result
; of that unit.
(def rows
  [["array" [stored-twin] 0] ["@array" [grown] 2] ["insert" [inserted] 2]
   ["%pair" [paired] 0] ["%first" [head-twin] 0] ["%push-array" [appended] 2]
   ["%push-array-mut" [cyclic] 2] ["%freeze" [frozen-twin] nil]
   ["%thaw" [thawed-twin] 2] ["list" [listed] 0] ["struct" [(keyed :k)] true]
   ["@struct" [(keyed :k "@struct")] true] ["set" [(set-made :type-of)] :set]
   ["string" [stringed] true] ["string/fuse" [fused] true]
   ["bytes" [byted] true]])

; Leek runs these by rules of their own, and reads no :spec for them
; (src/leek/natives.md), so leek-fibers.lisp calls them.
(def of-a-fiber ["fiber/new" "fiber/resume" "fiber/status" "fiber/value"])

(each [name unit result] in rows
  (assert (loads? unit name) (string name ": its unit loads it"))
  (expect-run (run-of unit) result []
              (string name ": a call that fits its :spec")))

(def declared
  (->array (map (fn [e] (get e :name)) (filter (fn [e] (get e :spec)) natives))))
(def held (concat (->array (map (fn [row] (get row 0)) rows)) of-a-fiber))

(defn lacking [names others]
  "Each of NAMES that OTHERS does not hold."
  (->array (filter (fn [n] (not (has? (seq->set others) n))) names)))

(assert (empty? (lacking declared held))
        (string "a declared native with no unit: " (lacking declared held)))
(assert (empty? (lacking held declared))
        (string "a unit for a native that declares none: "
                (lacking held declared)))

(println "leek-declared: ok")
