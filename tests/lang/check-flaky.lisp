(elle/epoch 22)
; audited: 2026-12-12
; std/check: the replay of a shrunk case that finds a flaky property, and the capabilities :deny withholds from each case.
; docs/stdlib/check/flaky.md
;
; The counter-factual: a run that replayed the original case instead of the
; shrunk one, or compared the replay's value instead of where it failed,
; still reports a steady property as steady. So each flaky property here
; changes where its shrunk case fails. A :deny that reached only the random
; cases still fails a noisy property, so one test asks the shrinker to keep
; the denial.

(def check ((import "std/check")))

(include-file "check/helpers.lisp")

(def digit (check:int 0 9))

; ── a replay of the shrunk case ───────────────────────────────────────
(let [r (check:run digit (fn [n] (< n 3)))]
  (assert (= [3 false] [(r :value) (r :flaky)])
          "a shrunk case that fails again is not flaky")
  (assert (= [4 0] [(r :cases) (r :skipped)])
          "and its replay counts in neither :cases nor :skipped"))

(let [@seen @{}
      r (check:run digit
                   (fn [n]
                     (let [fresh (nil? (get seen n))]
                       (put seen n true)
                       (not fresh))))]
  (assert (= [0 true] [(r :value) (r :flaky)])
          "a shrunk case whose replay passes is flaky"))

(let [@armed false
      g (fn [draw]
          (let [n (draw 10)]
            (when armed (error {:error :armed}))
            n))
      r (check:run g
                   (fn [n]
                     (when (>= n 3) (assign armed true))
                     (< n 3)))]
  (assert (= [:property 3] [(r :failed-in) (r :value)])
          "the shrunk case fails in the property")
  (assert (= true (r :flaky))
          "and its replay fails in the generator, which is flaky"))

(let [@failed false
      r (check:run digit
                   (fn [n]
                     (check:assume (not failed))
                     (assign failed true)
                     false))]
  (assert (= [0 true] [(r :value) (r :flaky)])
          "a shrunk case whose replay skips is flaky"))

(let [r (check:run (check:filter (fn [_] false) digit) (fn [_] true) :trials 1)]
  (assert (nil? (r :flaky)) "a run that gives up has no :flaky"))

(assert (nil? (get (check:run digit int?) :flaky)) "a run that passes has none")

(let [err (raises (fn []
                    (let [@seen @{}]
                      (check:assert digit
                                    (fn [n]
                                      (let [fresh (nil? (get seen n))]
                                        (put seen n true)
                                        (not fresh)))))))]
  (assert (= [:failed-assertion [0]] [(err :error) (err :choices)])
          "assert raises the same error for a flaky property"))

; ── :deny ─────────────────────────────────────────────────────────────
(defn noisy [n]
  (println n)
  true)

(let [r (check:run digit noisy :deny |:io|)]
  (assert (= [:property 0] [(r :failed-in) (r :value)])
          "a property that needs a withheld capability fails")
  (assert (= [:capability-denied |:io|]
             [(get (r :error) :error) (get (r :error) :denied)])
          "with the denial its call raised"))

(let [g (fn [draw]
          (let [n (draw 10)]
            (println n)
            n))
      r (check:run g int? :deny |:io|)]
  (assert (= [:generator nil] [(r :failed-in) (r :value)])
          "a generator that needs one fails in the generator")
  (assert (= :capability-denied (get (r :error) :error)) "with the denial"))

(let [r (check:run (check:int 0 1000)
                   (fn [n]
                     (when (>= n 5) (println n))
                     true) :deny |:io| :depth 0)]
  (assert (= [5 true] [(r :value) (r :minimal)])
          "each candidate of the shrinker is withheld the same set"))

(let [r (check:run digit
                   (fn [_]
                     (subprocess/system "true" [])
                     true) :deny |:exec|)]
  (assert (= |:exec| (get (r :error) :denied)) ":deny withholds :exec"))

(let [r (check:run digit noisy :deny |:io| :choices [7])]
  (assert (= [7 0] [(r :original) (r :value)]) "a replay is withheld the set"))

(let [r (check:run (check:filter odd? digit) odd? :deny |:io|)]
  (assert (r :passed) "a case still skips under :deny")
  (assert (> (r :skipped) 0) "through the fiber that withholds the set"))

(assert (= true (check:assert digit int? :deny |:io :exec|))
        "assert takes :deny")
(let [err (raises (fn [] (check:assert digit noisy :deny |:io|)))]
  (assert (= :failed-assertion (err :error)) "and fails the property it denies"))

(println "check-flaky: all tests passed")
