(elle/epoch 22)
; audited: 2026-12-21
; std/check: check:cover requires a share of the counted cases in a class, and a run that does not meet it fails.
; docs/stdlib/check/classes.md
;
; The counter-factual: a cover that compared a rounded percentage passes a
; share just above the count, so one test puts exactly 25 of 100 cases in a
; class and asks for 25 and for 25.5. A cover checked on every run would hide
; the case a failing run found, so one test fails a case beside an unmet
; cover.

(def check ((import "std/check")))

(include-file "check/helpers.lisp")

(def digit (check:int 0 9))

(defn covered [share ok & opts]
  "The run of a property that passes, and covers :it by SHARE with OK."
  (check:run digit
             (fn [n]
               (check:cover share ok :it)
               true) ...opts))

(defn uncovered [r]
  "The :uncovered of the error of the run R."
  (get (r :error) :uncovered))

; ── a cover the run meets ─────────────────────────────────────────────
(let [r (covered 100 true)]
  (assert (= [true {:it 100}] [(r :passed) (r :classes)])
          "a class every case is in meets a share of 100"))
(assert (= true (get (covered 0 false) :passed)) "a share of 0 is always met")
(assert (= true (get (covered 100 false :trials 0) :passed))
        "a cover that no counted case named requires nothing")
(assert (= true (get (covered 100 false :choices [7]) :passed))
        "and so a replay meets every cover")

; ── a cover the run does not meet ─────────────────────────────────────
(let [r (covered 1 false)]
  (assert (= [false nil nil] [(r :passed) (get r :failed-in) (get r :value)])
          "a run that does not meet a cover fails with no counterexample")
  (assert (= :check-uncovered (get (r :error) :error)) "and :check-uncovered")
  (assert (= [{:class :it :share 1 :count 0 :cases 100}] (uncovered r))
          "which names the class, its share, its count and the counted cases")
  (assert (= {} (r :classes)) "no case is in the class")
  (assert (all? (fn [part] (string/contains? (get (r :error) :message) part))
                [":it" "0 of 100" "1 in 100"])
          "and the message holds the same numbers"))

(assert (= [{:class :it :share 50 :count 0 :cases 20}]
           (uncovered (covered 50 false :trials 20)))
        "the counted cases are the random cases of the run")

; The enumerated case is call 1, so the random cases are calls 2 to 101, and
; calls 2 to 26 are in the class: exactly 25 of 100.
(defn quarter [share]
  "The run of a property whose first 25 random cases are in :quarter, which it
   covers by SHARE."
  (var calls 0)
  (check:run digit
             (fn [n]
               (assign calls (+ calls 1))
               (check:cover share (<= calls 26) :quarter)
               true) :depth 0))

(assert (= [true {:quarter 25}]
           [(get (quarter 25) :passed) (get (quarter 25) :classes)])
        "25 of 100 cases meet a share of 25")
(assert (= [{:class :quarter :share 25.5 :count 25 :cases 100}]
           (uncovered (quarter 25.5))) "and no share above it")

(defn twice [first second]
  "The unmet covers of a run that covers one empty class by two shares."
  (uncovered (check:run digit
                        (fn [n]
                          (check:cover first false :it)
                          (check:cover second false :it)
                          true))))
(assert (= [[90] [90]]
           [(map (fn [u] (u :share)) (twice 5 90))
            (map (fn [u] (u :share)) (twice 90 5))])
        "of two covers of one class, the larger share holds")

(let [r (check:run digit
                   (fn [n]
                     (each class in [:zeta :alpha :mid :beta]
                       (check:cover 10 false class))
                     (check:cover 10 true :met)
                     true))]
  (assert (= [:alpha :beta :mid :zeta] (map (fn [u] (u :class)) (uncovered r)))
          "each unmet class, in the order of the class names, and no met one"))

; ── the cases that name no cover ──────────────────────────────────────
(let [r (check:run digit
                   (fn [n]
                     (when (odd? n)
                       (check:cover 100 false :odd-only)
                       (check:assume false))
                     true))]
  (assert (= true (r :passed)) "a cover that only skipped cases named is none"))

(let [r (check:run (fn [draw]
                     (check:cover 100 false :never)
                     (draw 10)) (fn [n] (< n 5)) :depth 0)]
  (assert (= [:property 5] [(r :failed-in) (r :value)])
          "a run that fails on a case reports the case, and checks no cover"))

; The enumerated case is call 1. Calls 2 and 3 are random cases that pass and
; name a cover they do not meet, and each call after them skips.
(let [@calls 0
      r (check:run digit
                   (fn [n]
                     (assign calls (+ calls 1))
                     (check:cover 100 false :never)
                     (check:assume (< calls 4))
                     true) :depth 0 :skips 3)]
  (assert (= [3 :check-gave-up] [(r :cases) (get (r :error) :error)])
          "a run that gives up reports that, and checks no cover"))

; ── assert, and a bad share ───────────────────────────────────────────
(let [prop (fn [n]
             (check:cover 50 false :it)
             true)
      err (raises (fn [] (check:assert digit prop)))]
  (assert (= :check-uncovered (err :error)) "check:assert raises the error")
  (assert (= true (check:assert digit prop :trials 0))
          "and returns true when the run meets each cover"))

(let [r (check:run digit (fn [n] (check:cover 10 true "it")))]
  (assert (= "cover: expected the class to be a keyword, got it"
             (get (r :error) :message))
          "a class that is no keyword fails the case, in the name of cover"))

(each [share why] in [[101 "a share above 100"] [-1 "a share below 0"]
                      ["half" "a share that is no number"]]
  (let [r (covered share true)]
    (assert (= [:property :argument-error]
               [(r :failed-in) (get (r :error) :error)])
            (string why " fails the case that names it"))
    (assert (string/starts-with? (get (r :error) :message)
                                 "cover: expected the share to be a number")
            (string why ", in a message that names the call"))))

(println "check-cover: all tests passed")
