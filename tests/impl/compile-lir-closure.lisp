(elle/epoch 22)
; audited: 2026-12-20
; compile/lir reads a closure's own LIR: the closure's function, then each function it makes.
; docs/spec/form.md
;
; A closure's code object holds the LIR that runs, so compile/lir reads it
; there. A unit read this way names its slots and captures as a unit compiled
; from source does. A payload that dropped the slot names would read every
; slot as nil here, and still run.

(defn instrs [f]
  (mapcat (fn [b] (get b :instrs)) (get f :blocks)))
(defn of-kind [f kind]
  (filter (fn [i] (= (get i :kind) kind)) (instrs f)))

; ── A unit read from a closure ─────────────────────────────────────────

(defn g [c]
  (if c (fn [] (fn [] c)) 2))
(def unit (compile/lir g))

(assert (array? unit)
        "a unit read from a closure is an array of function structs")
(def head (get unit 0))
(assert (= 'g (get head :name)) "the closure's own function comes first")
(assert (integer? (get head :id)) "and carries its closure id")
(assert (nil? (get head :doc)) "g has no docstring")
(defn documented [x]
  "Adds one."
  (+ x 1))
(assert (= "Adds one." (get (get (compile/lir documented) 0) :doc))
        "a function's :doc is its docstring")
(assert (= 3 (length unit)) "then each function it makes, at any depth")
(def ids (map (fn [f] (get f :id)) (rest unit)))
(assert (= ids (sort ids)) "in the order of closure id")
(each f in unit
  (each make in (of-kind f :make-closure)
    (assert (not (nil? (find (fn [h] (= (get h :id) (get make :closure-id)))
                             unit)))
            "each make-closure names a function of the unit")))
(each f in (rest unit)
  (assert (= ['c] (get f :captures)) "each nested function captures c by name"))

; ── Slots ──────────────────────────────────────────────────────────────

(defn f [coll]
  (def a @[])
  (push a (get coll 0))
  (length a))
(def fu (compile/lir f))
(assert (= 1 (length fu)) "f makes no closure, so its unit is f alone")
(def slots (get (get fu 0) :slots))
(assert (= 'coll (get slots 0)) "the parameter holds the slot of its index")
(assert (not (nil? (find (fn [s] (= s 'a)) slots))) "a slot holds a")
(def from-source
  (find (fn [x] (= (get x :name) 'f))
        (compile/lir "(defn f [coll] (def a @[]) (push a (get coll 0)) (length a))"
                     "<compile-lir-closure>")))
(assert (= (get from-source :slots) slots)
        "the closure's slots name what the source's do")

; ── Refusals ───────────────────────────────────────────────────────────

(def [ok? err] (protect (compile/lir length)))
(assert (and (not ok?) (= :type-error (get err :error)))
        "a native function is refused")
(def [ok2? err2] (protect (compile/lir "(defn h [] 1)")))
(assert (and (not ok2?) (= :type-error (get err2 :error)))
        "source text without a name is refused")

(println "compile-lir-closure: ok")
