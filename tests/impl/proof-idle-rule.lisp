(elle/epoch 22)
; audited: 2026-12-23
; A rule of std/proof whose inputs hold no new tuple spends a few units of fuel, however many tuples they hold.
; docs/stdlib/proof.md
; docs/runtime.md
;
; Fuel counts calls and backward jumps, so it repeats exactly on every machine
; and tier, where a clock does not. The counter-factual: a rule that joins,
; sorts and inserts nothing answers what one that ends at once does, and
; spends 35 to 87 units. Most rules of a fixpoint over a small input are idle.

(def proof ((import "std/proof")))

(def budget 100000000)

(defn fuel-of [thunk]
  "The fuel a call of THUNK spends."
  (let [f (fiber/new thunk |:fuel|)]
    (fiber/set-fuel f budget)
    (fiber/resume f)
    (assert (= :dead (fiber/status f)) "the thunk ends inside its budget")
    (- budget (fiber/fuel f))))

(defn pairs-of [n]
  "A relation of N pairs."
  (proof:relation (map (fn [i] [i i]) (range n))))

; Each rule adds to OUT from the variable V, and may read the relation R.
(def rules
  {:from-join-relation (fn [out v r]
                         (proof:from-join out v r (fn [k a b] [a b])))
   :from-join-variable (fn [out v r]
                         (proof:from-join out v v (fn [k a b] [a b])))
   :from-antijoin (fn [out v r] (proof:from-antijoin out v r (fn [k a] [k a])))
   :from-map (fn [out v r] (proof:from-map out v (fn [t] t)))
   :from-leapjoin (fn [out v r]
                    (proof:from-leapjoin out v
                      (proof:prefix-filter (fn [t] true)) (fn [t _] t)))})

(defn idle-fuel [rule n]
  "The fuel RULE spends on a variable of N tuples, none of them new."
  (let [it (proof:iteration)
        v (proof:variable it "v")
        out (proof:variable it "out")
        r (pairs-of n)]
    (proof:insert v r)
    (assert (proof:changed? it) "the tuples are new for one round")
    (assert (not (proof:changed? it)) "and then stable")
    (fuel-of (fn [] (rule out v r)))))

(each [name rule] in (pairs rules)
  (let [few (idle-fuel rule 1)
        many (idle-fuel rule 1000)]
    (assert (<= few 25) (string name " with nothing new spends " few " units"))
    (assert (= few many)
            (string name " with nothing new spends " many
                    " units over 1000 tuples, and " few " over 1"))))

(println "proof-idle-rule: ok")
