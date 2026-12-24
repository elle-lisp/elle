(elle/epoch 22)
; audited: 2026-12-23
; std/check: a run yields to the scheduler at fixed places, so a timer around it ends it there.
; docs/stdlib/check/time.md
;
; The counter-factual: a run that never yields outlasts any timer. A run that
; yields at each case or each candidate passes every timer test, so most
; tests here count the yields, and a count that follows the cases is wrong.
;
; The trap: a timer test needs a run that outlasts its timer on any machine.
; So `slow` waits a millisecond by the clock, which bounds a run from below.

(def check ((import "std/check")))

(def g (check:int 0 1000))

(defn yields-of [thunk]
  "How often THUNK yields to the scheduler. A fiber whose mask holds :io
   catches each yield of the code it resumes, and a resume answers it."
  (let [f (fiber/new thunk |:io|)
        @n 0]
    (fiber/resume f)
    (while (fiber/signaled? f :io)
      (assign n (+ n 1))
      (fiber/resume f nil))
    n))

(defn never [_]
  false)

; ── the search yields before each phase ───────────────────────────────
(assert (= 2 (yields-of (fn [] (check:run g int? :trials 10))))
        "a run yields before the enumeration and before the random cases")
(assert (= 2 (yields-of (fn [] (check:run g int? :trials 1000))))
        "whatever the count of its cases")
(assert (= 2 (yields-of (fn [] (check:run g int? :depth 0 :trials 0))))
        "and before a phase that holds no case")
(assert (= 1 (yields-of (fn [] (check:run g int? :choices [7]))))
        "a replay is one phase")
(assert (= 1 (yields-of (fn [] (check:enumerate g 9))))
        "check:enumerate searches one phase")
(assert (= 1 (yields-of (fn [] (check:sample g :count 50))))
        "and so does check:sample")

(defn below-2000 [n]
  (< n 2000))
(let [at (meta/origin below-2000)
      key (string (at :file) ":" (at :line) ":" (at :col))]
  (vm/config-set :check-cases (json/serialize [{:origin key :choices [7]}]))
  (assert (= 3 (yields-of (fn [] (check:assert g below-2000 :trials 10))))
          "the stored cases of check:assert are a phase of their own")
  (vm/config-set :check-cases nil))

; ── the shrinker yields before each sweep ─────────────────────────────
; No step shrinks the case [0], so the shrinker runs its three sweeps once,
; and then the sweep of the steps that run last: the replay, four sweeps, and
; the shrunk case again.
(assert (= 6 (yields-of (fn [] (check:run g never :choices [0]))))
        "a case that no step shrinks yields before each of four sweeps")
(assert (= 6 (yields-of (fn [] (check:run g never))))
        "and a search that fails yields before no later phase")

; The third sweep lowers 1000 to 17, so the three run once more before the
; last one.
(assert (= 9 (yields-of (fn [] (check:run g (fn [n] (< n 17)) :choices [1000]))))
        "a round that shrinks the case runs the sweeps again")

; Each deletion of a run of the 45 elements passes, and leaves another
; sequence because the elements differ. So the first sweep runs a thousand
; candidates, and the cap stops the shrinker inside it.
(assert (= 3
           (yields-of (fn []
                        (check:run (check:array-of g 45)
                                   (fn [xs] (< (length xs) 45))
                                   :choices [45 ...(range 1 46)]))))
        "a sweep of a thousand candidates yields once")

; ── the explanation yields before each part ───────────────────────────
(def pair (check:tuple (check:int 0 100) (check:int 0 100)))

(defn explained [n]
  "The yields of the run that explains the case [0 50] with N variations."
  (yields-of (fn []
               (check:run pair (fn [[a b]] (< b 50)) :choices [0 50] :explain n))))

(assert (= 3 (- (explained 10) (explained 0)))
        "the explanation yields before the pair and before each of its parts")
(assert (= (explained 10) (explained 40)) "whatever the count of variations")

; ── a timer ends a run at a yield ─────────────────────────────────────
(var cases 0)
(defn slow [n]
  "Whether fewer than 70 cases ran, after a millisecond by the clock."
  (assign cases (+ cases 1))
  (let [until (+ (clock/monotonic) 0.001)]
    (while (< (clock/monotonic) until) nil))
  (< cases 70))

; The enumeration at depth 60 runs 61 cases, which outlast the timer. The
; yield before the random cases is the first place the timer can win.
(assert (nil? (ev/timeout 0.05 (fn [] (check:run g slow :depth 60))))
        "a timer ends a run at the first yield after it is due")
(assert (= 61 cases) "which is the yield after the enumeration")

(assert (= true
           (get (ev/timeout 60 (fn [] (check:run g int? :trials 10))) :passed))
        "a run that ends before its timer answers its result")

(assert (nil? (ev/timeout 0.05
                          (fn []
                            (check:run g
                                       (fn [n]
                                         (ev/sleep 30)
                                         true)))))
        "a timer ends a case that waits on the scheduler, inside the case")

; ── where a run does not yield ────────────────────────────────────────
(defn run-it []
  (check:run g int? :trials 10))

(let [f (fiber/new run-it |:error| :deny |:io|)]
  (assert (= true (get (fiber/resume f) :passed))
          "a run in a fiber that withholds :io does not yield, and ends"))

(let [[ok? err] (protect (eval '(run) {'run run-it}))]
  (assert (= [false :eval-error] [ok? (get err :error)])
          "eval holds no suspension, so it refuses a run"))

(println "check-time: all tests passed")
