(elle/epoch 22)
; audited: 2026-12-21
; std/check: a run tests the case of each example before the enumeration, and refuses a value its generator does not make.
; docs/stdlib/check/examples.md
;
; The counter-factual: a run that tested its examples after the enumeration
; still fails on a failing example, and shrinks it to the same case. A run
; that reflected each example as its turn came raises only after the
; examples before it ran. So each test here records the values the property
; saw, in order.
;
; The trap: a file's stored cases can arrive set, from the store that runs it.
; So the file clears them first, and the one test of a stored case sets its
; own.

(def check ((import "std/check")))

(include-file "check/helpers.lisp")

(vm/config-set :check-cases nil)

(def digit (check:int 0 9))
(defn holds [_]
  true)
(defn below-5 [v]
  (< v 5))

(defn seen-by [run g prop & opts]
  "What RUN answers for PROP over G under OPTS, or the error it raises, and
   the values PROP saw, in order: [answer seen]."
  (let [seen @[]
        [_ r] (protect (run g
                            (fn [v]
                              (push seen v)
                              (prop v)) ...opts))]
    [r (freeze seen)]))

(defn refused [why run g opts said]
  "Assert that RUN over G under OPTS raises :argument-error before any case
   runs, in a message that contains SAID."
  (let [[err seen] (seen-by run g holds ...opts)]
    (assert (= :argument-error (get err :error)) why)
    (assert (string/contains? (err :message) said)
            (string why ", in a message that says " said))
    (assert (empty? seen) (string why ", before any case runs"))))

; ── the order of the cases ────────────────────────────────────────────
(let [[r seen] (seen-by check:run digit holds :examples [7 3] :depth 1 :trials 0)]
  (assert (= [7 3 0 1] seen) "each example in order, then the enumeration")
  (assert (= [true 4 0] [(r :passed) (r :cases) (r :skipped)])
          "and each example is a case"))

(let [[r seen] (seen-by check:run digit holds :examples [7] :depth 0 :trials 3)]
  (assert (= [7 0] (slice seen 0 2)) "an example, the enumeration")
  (assert (= [5 5] [(length seen) (r :cases)]) "then the random cases"))

(each none in [[] nil]
  (let [[r seen] (seen-by check:run digit holds :examples none :depth 0
                          :trials 0)]
    (assert (= [0] seen) (string "the examples " none " are no case"))))

(let [[r seen] (seen-by check:run digit holds :examples [7 3] :choices [5])]
  (assert (= [[5] 1] [seen (r :cases)])
          "a run that gives :choices tests that case and no example"))

(let [[r _] (seen-by check:run digit (fn [v] (check:assume (< v 5)))
                     :examples [7 3] :depth 0 :trials 0)]
  (assert (= [true 2 1] [(r :passed) (r :cases) (r :skipped)])
          "an example that skips is a skip, and the run goes on"))

(let [classed (fn [v] (check:classify true :any))
      r (check:run digit classed :examples [7 3] :depth 0 :trials 5)]
  (assert (= {:any 5} (r :classes)) "an example counts toward no class"))

; Reflecting through the generator that withholds would find a bare function.
(let [r (check:run digit holds :examples [7] :deny |:io| :depth 0 :trials 0)]
  (assert (= [true 2] [(r :passed) (r :cases)])
          "a run that withholds capabilities reflects its examples"))

; ── an example that fails ─────────────────────────────────────────────
(let [[r seen] (seen-by check:run digit below-5 :examples [3 8 9] :shrinks 0)]
  (assert (= [3 8] (slice seen 0 2))
          "the run tests each example up to one that fails")
  (assert (not (hits? seen 9)) "and no example after it")
  (assert (= [false 2 8 8] [(r :passed) (r :cases) (r :original) (r :value)])
          "the failing case is the example"))

(let [r (check:run digit below-5 :examples [3 8 9])]
  (assert (= [8 5 [5]] [(r :original) (r :value) (r :choices)])
          "and it shrinks as any failing case does"))

; ── what a run refuses ────────────────────────────────────────────────
(each bad in [3 "73" {:a 7} |7|]
  (refused (string "run refuses the examples " bad) check:run digit
           [:examples bad] "run: expected :examples to be an array"))
(refused "run refuses a value g does not make" check:run digit
         [:examples [7 30 3]]
         "run: expected each example to be a value g makes, got 30")
(refused "and a generator that does not reflect" check:run (check:map inc digit)
         [:examples [7]]
         "reflect: expected a generator that reflects, got a map without :from")
(refused "and a bad example beside :choices" check:run digit
         [:examples [30] :choices [1]] "each example to be a value g makes")
(refused "assert refuses as run does" check:assert digit [:examples [30]]
         "assert: expected each example to be a value g makes, got 30")

; ── assert ────────────────────────────────────────────────────────────
(assert (= true (check:assert digit holds :examples [7 3] :depth 0 :trials 0))
        "assert passes when each example passes")

(let [err (raises (fn [] (check:assert digit below-5 :examples [3 8])))]
  (assert (= :failed-assertion (err :error)) "assert fails on a failing example")
  (assert (string/contains? (err :message) "from an example")
          "and says the case came from an example")
  (assert (= [5] (err :choices)) "with the choices of the shrunk case"))

(let [err (raises (fn [] (check:assert digit below-5 :examples [3])))]
  (assert (string/contains? (err :message) "from seed 0")
          "a random case names its seed, and no example"))

(let [err (raises (fn [] (check:assert digit below-5 :examples [3] :depth 5)))]
  (assert (= :enumeration (err :origin)) "the enumeration finds 5")
  (assert (string/contains? (err :message) "from the enumeration at depth 5")
          "and the message names its depth")
  (assert (not (string/contains? (err :message) "seed")) "and no seed"))

; ── stored cases come first ───────────────────────────────────────────
(defn key-of [f]
  "The key of the property F: its origin, as file:line:col."
  (let [at (meta/origin f)]
    (string (at :file) ":" (at :line) ":" (at :col))))

(def order @[])
(defn noting [v]
  (push order v)
  (< v 8))

(vm/config-set :check-cases (json/serialize
                              [{:origin (key-of noting) :choices [6]}]))
(assert (= true (check:assert digit noting :examples [7] :depth 0 :trials 0))
        "assert passes on a stored case and an example")
(assert (= [6 7 0] (freeze order))
        "the stored case, the example, the enumeration")
(let [err (raises (fn [] (check:assert digit noting :examples [9])))]
  (assert (string/contains? (err :message) "from an example")
          "an example that fails after a stored case that passes"))
(vm/config-set :check-cases (json/serialize
                              [{:origin (key-of noting) :choices [9]}]))
(let [err (raises (fn [] (check:assert digit noting :examples [9])))]
  (assert (string/contains? (err :message) "from a stored case")
          "a stored case that fails is not an example"))
(vm/config-set :check-cases nil)

(println "check-examples: all tests passed")
