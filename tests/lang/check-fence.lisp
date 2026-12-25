(elle/epoch 22)
; audited: 2026-12-23
; std/check: a run whose mediator refuses vm/config with :confined takes its defaults, and any other error leaves the run.
; docs/stdlib/check/fence.md
;
; The counter-factual: a run that caught every error of the read passes each
; test of :confined. So some tests here refuse with another error, and
; require it to leave the run. A run that ignored the refusal would read the
; seed the VM holds, so the VM holds one that finds another case.
;
; The trap: check:assert reads the seed again when a property fails. A test
; of properties that pass never reaches that read. A native property has no
; key, so a test of the stored cases needs a closure.
;
; The trap: the first request a fiber raises after fiber/refuse stops at the
; mediator, though its mask omits :io. So the mediator here names :io, and
; raises each request again.

(def check ((import "std/check")))

(include-file "check/helpers.lisp")

(def digit (check:int 0 1000))
(defn below-50 [n]
  (< n 50))

(defn mediated [answer thunk]
  "Run THUNK in a fiber that withholds :ambient and :inspect, and pass its :io
   requests on. ANSWER takes the arguments of each denied call, and answers
   [:grant value] or [:refuse error]. [outcome asked]: what protect answers
   for THUNK, and the primitive and first argument of each denied call."
  (let [f (fiber/new (fn [] (protect (thunk))) |:ambient :inspect :io :error|
                     :deny |:ambient :inspect|)
        asked @[]]
    (fiber/resume f)
    (while (= :paused (fiber/status f))
      (if (fiber/signaled? f :io)
        (fiber/resume f (emit :io (fiber/value f)))
        (let [{:primitive primitive :args args} (fiber/value f)
              [how v] (answer args)]
          (push asked [primitive (get args 0)])
          (if (= how :grant) (fiber/resume f v) (fiber/refuse f v)))))
    [(fiber/value f) (freeze asked)]))

(defn refusing [err]
  "The answer of a mediator that refuses every denied call with ERR."
  (fn [_] [:refuse err]))

(def confined {:error :confined :message "not available inside the fence"})

(defn fenced [thunk]
  "What THUNK returns or raises in a fence that refuses with :confined."
  (get (get (mediated (refusing confined) thunk) 0) 1))

(defn seeded [& seed]
  "The run of below-50 on random cases alone, unshrunk, given SEED."
  (check:run digit below-50 :depth 0 :shrinks 0 ...seed))

(vm/config-set :check-cases nil)
(vm/config-set :seed 5)
(assert (not (= (seeded :seed 0) (seeded))) "seeds 0 and 5 find other cases")

; ── the seed ──────────────────────────────────────────────────────────
(assert (= (seeded :seed 0) (fenced (fn [] (seeded))))
        "a refused seed is seed 0, whatever seed the VM holds")
(assert (= (seeded :seed 0) (fenced (fn [] (seeded :seed nil))))
        "and a nil :seed is no seed")
(assert (= true (get (fenced (fn [] (check:run digit int?))) :passed))
        "a property that holds passes in the fence")

(let [[[ok? r] asked] (mediated (refusing confined) (fn [] (seeded :seed 42)))]
  (assert ok? "a run with a seed of its own ends in the fence")
  (assert (= (seeded :seed 42) r) "with the result it has outside")
  (assert (empty? asked) "and reads no setting"))

(let [[[_ r] asked] (mediated (fn [_] [:grant 5]) (fn [] (seeded)))]
  (assert (= (seeded :seed 5) r)
          "a mediator that grants the read gives the seed")
  (assert (= [["vm/config" :seed]] asked) "which is the one setting a run reads"))

; ── a failing property ────────────────────────────────────────────────
(let [r (fenced (fn [] (check:run digit below-50 :seed 42)))]
  (assert (= [false 50 [50]] [(r :passed) (r :value) (r :choices)])
          "a failing property shrinks in the fence"))

(each opts in [[] [:seed 42]]
  (let [err (fenced (fn [] (check:assert digit below-50 ...opts)))]
    (assert (= [:failed-assertion [50]] [(err :error) (get err :choices)])
            (string "check:assert raises its counterexample, given " opts))))
(assert (= true (fenced (fn [] (check:assert digit int?))))
        "check:assert passes in the fence")

(defn printed [thunk]
  "The text THUNK prints, whatever it raises."
  (with-temp-dir dir
    (let [path (path/join dir "out")
          out (port/open path :write)]
      (parameterize ((*stdout* out))
        (protect (thunk)))
      (port/close out)
      (file/read path))))

(defn failing []
  (check:assert digit below-50))
(assert (string/starts-with? (printed failing) "check-case ")
        "a failure from the seed the VM holds is reported")
(assert (= "" (printed (fn [] (fenced failing))))
        "a failure in the fence did not come from that seed")

; ── the stored cases ──────────────────────────────────────────────────
(stored [(key-of below-50) [70]])
(defn replaying []
  (check:assert digit below-50 :depth 0 :trials 0))
(assert (= :stored (get (raises replaying) :origin))
        "outside a fence the stored case replays")
(assert (= true (fenced replaying)) "a refused text holds no stored case")
(vm/config-set :check-cases nil)
(vm/config-set :seed nil)

; ── every other error leaves the run ──────────────────────────────────
(each err in [{:error :no-budget :message "no"} {:message "no kind"} :confined
              "confined"]
  (assert (= [false err] (get (mediated (refusing err) (fn [] (seeded))) 0))
          (string "the seed read raises " err))
  (assert (= [false err]
             (get (mediated (refusing err)
                            (fn [] (check:assert digit below-50 :seed 1))) 0))
          (string "the read of the stored cases raises " err)))

; No mediator answers a spawned fiber. Its scheduler refuses the call, and the
; error is the denial itself.
(let [f (fiber/new (fn [] (ev/join (ev/spawn (fn [] (protect (seeded))))))
                   |:error| :deny |:ambient|)
      [ok? err] (fiber/resume f)]
  (assert (= [false :capability-denied] [ok? (get err :error)])
          "a scheduler's own refusal leaves the run"))

; ── the fence still holds ─────────────────────────────────────────────
(each key in [:seed :check-cases]
  (assert (= confined (fenced (fn [] (vm/config key))))
          (string "a call of vm/config for " key " is refused"))
  (assert (= confined
             (fenced (fn []
                       (seeded)
                       (vm/config key))))
          (string "and still refused after a run, for " key)))

(let [r (fenced (fn [] (check:run digit (fn [_] (vm/config :seed)))))]
  (assert (= [:property confined] [(r :failed-in) (r :error)])
          "a property that calls vm/config fails with the refusal"))

(println "check-fence: all tests passed")
