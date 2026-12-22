(elle/epoch 22)
; audited: 2026-12-21
; std/check: check:classify puts a case in a class, and a run counts each class over its random cases that pass.
; docs/stdlib/check/classes.md
;
; The counter-factual: a run that counted every case it ran would count the
; enumerated cases, the cases that skip, and each candidate of the shrinker.
; So each test here runs such cases beside the random ones, and names the
; count the random cases alone give.

(def check ((import "std/check")))

(include-file "check/helpers.lisp")

(def digit (check:int 0 9))

(defn classes-of [prop & opts]
  "The :classes of the run of PROP on a digit."
  (get (check:run digit prop ...opts) :classes))

(defn in-any [n]
  (check:classify true :any)
  true)

; ── a class counts the random cases that pass ─────────────────────────
(assert (= {:any 100} (classes-of in-any)) "each random case of the default run")
(assert (= {:any 37} (classes-of in-any :trials 37)) "which :trials sets")
(assert (= {} (classes-of int?)) "a property that names no class has none")
(assert (= {}
           (classes-of (fn [n]
                         (check:classify false :none)
                         (check:classify nil :nil)
                         true))) "and a class no case is in has no key")

(let [classes (classes-of (fn [n]
                            (check:classify (even? n) :even)
                            (check:classify (odd? n) :odd)
                            (check:classify (even? n) :even)
                            true))]
  (assert (= 100 (+ (classes :even) (classes :odd)))
          "a case is in a class once, however often it names the class")
  (assert (< 0 (classes :even) 100) "and the classes divide the cases"))

(let [low-digit (fn [draw]
                  (let [n (draw 10)]
                    (check:classify (< n 5) :low)
                    n))
      r (check:run low-digit
                   (fn [n]
                     (check:classify (>= n 5) :high)
                     true))]
  (assert (= 100 (+ (get (r :classes) :low) (get (r :classes) :high)))
          "a generator names a class as a property does"))

(let [made (fn [draw]
             (check:classify true :made)
             (draw 10))
      r (check:run made
                   (fn [n]
                     (check:classify true :tested)
                     true))]
  (assert (= {:made 100 :tested 100} (r :classes))
          "a case keeps the classes of its generator beside its property's"))

(assert (= true
           (get (check:run digit
                           (fn [n]
                             (and (= true (check:classify 1 :truthy))
                                  (= false (check:classify nil :falsy))
                                  (= true (check:cover 0 :yes :truthy))
                                  (= false (check:cover 0 false :falsy)))))
                :passed)) "each call returns whether its condition is true")

; ── the cases that do not count ───────────────────────────────────────
(assert (= {} (classes-of in-any :trials 0)) "the enumeration counts nothing")
(assert (= {:any 10} (classes-of in-any :depth 9 :trials 10))
        "whatever its depth")
(assert (= {} (classes-of in-any :choices [7])) "a replay counts nothing")

(let [r (check:run digit
                   (fn [n]
                     (check:classify true :seen)
                     (check:assume (even? n))
                     true))]
  (assert (< 0 (r :skipped)) "some cases skip after they name the class")
  (assert (= {:seen 100} (r :classes)) "and a case that skips counts nothing"))

; The enumerated case is call 1, and four random cases pass before call 6
; fails. Each candidate of the shrinker then names the class again.
(var calls 0)
(let [r (check:run digit
                   (fn [n]
                     (assign calls (+ calls 1))
                     (check:classify true :any)
                     (check:cover 100 false :never)
                     (< calls 6)) :depth 0)]
  (assert (= [false :property] [(r :passed) (r :failed-in)])
          "a run that fails on a case reports that case")
  (assert (= {:any 4} (r :classes))
          "with the random cases that passed before it, and no candidate")
  (assert (nil? (r :error)) "and it checks no cover"))

(let [r (check:run digit
                   (fn [n]
                     (check:classify true :any)
                     (check:assume false)))]
  (assert (= [:check-gave-up {}] [(get (r :error) :error) (r :classes)])
          "a run that gives up counted nothing"))

(assert (= {:any 100} (classes-of in-any :deny |:io|))
        "a class passes through the fiber that withholds :deny")

; ── a bad class ───────────────────────────────────────────────────────
(let [r (check:run digit (fn [n] (check:classify true "any")))]
  (assert (= [:property :argument-error]
             [(r :failed-in) (get (r :error) :error)])
          "a class that is no keyword fails the case that names it")
  (assert (= "classify: expected the class to be a keyword, got any"
             (get (r :error) :message)) "and the message names the call"))

(let [r (check:run (fn [draw]
                     (check:classify true 7)
                     (draw 2)) int?)]
  (assert (= :generator (r :failed-in)) "in the generator, when it calls"))

(println "check-classes: all tests passed")
