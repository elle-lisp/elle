# The same failure

<!-- audited: 2026-12-23 -->

When two failing cases are the same failure: where each failed, and what each raised.

A generator and a property can hold more than one defect, and
[check:run](../check.md) reports one. Each step after the first failing case
compares a case with a failure. [The shrinker](shrink.md) compares each
candidate with the first failing case. [The replay](flaky.md) and
[the explanation](explain.md) compare a case with the shrunk case. Each step
asks whether the two cases are the same failure.

Two failing cases are the same failure when they share each of these that
applies:

| A case that | Shares |
|-------------|--------|
| failed | the place: the generator or the property |
| returned `false` or `nil` from its property | that it raised nothing |
| raised a struct that holds `:error` | the `:error` and the `:reason`, as [errors](../../errors.md) names them |
| raised `:failed-assertion` | the `:syntax` too, which is the form its `assert` tested |
| raised any other value | the type of the value |

No other part of an error counts. A message or a field can hold the value of
the case, and such an error differs on each case, so no candidate would be the
same failure.

A case that raises `:too-big` never shrinks onto the division by zero that
simpler cases reach, and a string is not the same failure as an integer:

```lisp
(def check ((import "std/check")))
(def g (check:int 0 1000))
(defn two-defects [n]
  (when (> n 500) (error {:error :too-big :message (string n " is too big")}))
  (when (> n 100) (/ n 0))
  true)
(def r (check:run g two-defects :choices [545]))
(assert (= [501 :too-big] [(r :value) (get (r :error) :error)]))
(def low (check:run g two-defects :choices [300]))
(assert (= [101 :division-by-zero] [(low :value) (get (low :error) :error)]))
(defn two-types [n]
  (when (> n 500) (error (string n " is too big")))
  (when (> n 100) (error n))
  true)
(assert (= "501 is too big" (get (check:run g two-types :choices [545]) :error)))
```

Two `assert` forms in one property are two failures. One form written at two
places is one failure:

```lisp
(def check ((import "std/check")))
(def g (check:int 0 1000))
(defn two-forms [n]
  (assert (< n 500))
  (assert (not (< 100 n 400))))
(assert (= 500 (get (check:run g two-forms :choices [545]) :value)))
(defn one-form [n]
  (if (> n 500) (assert (< n 50)) (assert (< n 50))))
(assert (= 50 (get (check:run g one-form :choices [545]) :value)))
```

A generator that raises fails its case in the generator, and that case has no
value. Seed 1 first finds a case that fails in the property, so its shrinking
passes over 36:

```lisp
(def check ((import "std/check")))
(defn raises-at [bad]
  (fn [draw]
    (let [n (draw 1001)]
      (when (bad n) (error {:error :bad-draw :message (string n)}))
      n)))
(def r (check:run (raises-at (fn [n] (= n 36))) (fn [n] (< n 30)) :seed 1))
(assert (= [:property 30] [(r :failed-in) (r :value)]))
(def g (check:run (raises-at (fn [n] (>= n 500))) (fn [n] true) :seed 1))
(assert (= [:generator nil [500]] [(g :failed-in) (g :value) (g :choices)]))
(assert (= :bad-draw (get (g :error) :error)))
```
