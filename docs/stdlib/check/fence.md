# A run in a fence

<!-- audited: 2026-12-23 -->

A run whose mediator refuses `vm/config` with a `:confined` error takes its defaults, as if the setting held nil.

A fence is a fiber that withholds capabilities, and a mediator that answers
each denied call ([mediation](../../signals/mediation.md)). `vm/config` needs
`:ambient`, so a fence that withholds `:ambient` decides whether a run reads a
setting. A mediator that grants the read gives the run the value.

A mediator says that a call is not available in its fence with an error struct
whose `:error` is `:confined`. When it refuses a setting this way, the run
goes on without the setting:

| Setting | Read when | A `:confined` refusal gives |
|---------|-----------|-----------------------------|
| `:seed` | the call gives no `:seed` | the seed 0 |
| `:check-cases` | the property of a `check:assert` has a key, and the call gives no `:choices` | no stored case to replay |

A failing `check:assert` with no `:seed` also asks whether `:seed` holds a
value, to decide whether to [report the case](store.md). A `:confined` refusal
means that it holds none.

Every other error of the read leaves the run. One is `:capability-denied`,
with which a scheduler refuses a denied call. The rule covers the reads of the
run alone: a generator or a property that calls `vm/config` is refused as any
other code in the fence is.

A run also yields to the scheduler ([the time of a run](time.md)). A mediator
that names `:io` in its mask raises each request again, and resumes the run
with the answer.

```lisp
(def check ((import "std/check")))
(defn fenced [reason thunk]
  "What THUNK returns or raises in a fiber that withholds :ambient, whose
   mediator refuses each denied call with an error of REASON."
  (let [f (fiber/new (fn [] (protect (thunk))) |:ambient :io :error|
                     :deny |:ambient|)]
    (fiber/resume f)
    (while (= :paused (fiber/status f))
      (if (fiber/signaled? f :io)
        (fiber/resume f (emit :io (fiber/value f)))
        (fiber/refuse f {:error reason :message "not available in the fence"})))
    (get (fiber/value f) 1)))
(def digit (check:int 0 99))
(defn below-50 [n]
  (< n 50))
(assert (= (check:run digit below-50 :seed 0)
           (fenced :confined (fn [] (check:run digit below-50))))
        "a refused seed is seed 0")
(def err (fenced :confined (fn [] (check:assert digit below-50))))
(assert (= [:failed-assertion [50]] [(err :error) (err :choices)])
        "a failing property shrinks, and raises its own error")
(assert (= :no-budget
           (get (fenced :no-budget (fn [] (check:run digit below-50))) :error))
        "another error leaves the run")
(assert (= :confined (get (fenced :confined (fn [] (vm/config :seed))) :error))
        "a call of vm/config is still refused")
```
