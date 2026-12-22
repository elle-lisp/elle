(elle/epoch 22)
; audited: 2026-12-21
; std/check: the shrinker, the flaky replay and the explanation each hold a case to the same failure.
; docs/stdlib/check/failure.md
;
; The counter-factual: a comparison of the place alone keeps any candidate
; that fails in the property. So each property here holds a second defect on
; simpler cases, and each test names the defect the shrunk case kept. A
; comparison of the whole error keeps no candidate, so each error here holds
; the value of its case.

(def check ((import "std/check")))

(def g (check:int 0 1000))

(defn shrunk [prop]
  "The run of PROP on G that starts from the case 545."
  (check:run g prop :choices [545]))

(defn too-big [n]
  {:error :too-big :n n :message (string n " is too big")})

(defn parse-error [reason n]
  {:error :parse-error :reason reason :at n :message (string "at " n)})

; ── what two raised errors share ──────────────────────────────────────
(let [r (shrunk (fn [n]
                  (when (> n 500) (error (too-big n)))
                  (when (> n 100) (/ n 0))
                  true))]
  (assert (= 501 (r :value)) "a raise never shrinks onto another :error")
  (assert (= [:too-big 501] [(get (r :error) :error) (get (r :error) :n)])
          "and the fields that hold the case do not stop the shrinker"))

(let [r (shrunk (fn [n]
                  (when (> n 500) (error (parse-error :eof n)))
                  (when (> n 100) (error (parse-error :junk n)))
                  true))]
  (assert (= [501 :eof] [(r :value) (get (r :error) :reason)])
          "nor onto another :reason of one :error"))

; ── a raise and a return ──────────────────────────────────────────────
(let [r (shrunk (fn [n]
                  (when (> n 500) (error (too-big n)))
                  (< n 100)))]
  (assert (= 501 (r :value)) "a raise never shrinks to a returned false"))

(let [r (shrunk (fn [n]
                  (when (< 100 n 500) (error (too-big n)))
                  (< n 500)))]
  (assert (= [500 nil] [(r :value) (r :error)])
          "and a returned false never shrinks to a raise"))

(let [r (shrunk (fn [n]
                  (cond
                    (> n 500) false
                    (> n 100) nil
                    true true)))]
  (assert (= 101 (r :value)) "a returned false and a returned nil are one"))

; ── two assertions ────────────────────────────────────────────────────
(let [r (shrunk (fn [n]
                  (assert (< n 500) (string n " is not under 500"))
                  (assert (not (< 100 n 400)))))]
  (assert (= 500 (r :value)) "two assert forms are two failures"))

(let [r (shrunk (fn [n] (if (> n 500) (assert (< n 50)) (assert (< n 50)))))]
  (assert (= 50 (r :value)) "and one form at two places is one"))

(let [r (shrunk (fn [n]
                  (when (> n 500)
                    (error {:error :mine :syntax n :message "raised"}))
                  true))]
  (assert (= 501 (r :value)) "the :syntax of another error does not count"))

; ── a raised value that is no error struct ────────────────────────────
(let [r (shrunk (fn [n]
                  (when (> n 500) (error (string n " is too big")))
                  (when (> n 100) (error n))
                  true))]
  (assert (= "501 is too big" (r :error)) "a string is no integer"))

(let [r (shrunk (fn [n]
                  (when (> n 500) (error {:n n}))
                  (when (> n 400) (error @{:n n}))
                  (when (> n 300) (error {:error :low :n n}))
                  (when (> n 100) (error [n]))
                  true))]
  (assert (= {:n 501} (r :error))
          "a struct that holds no :error is its type, and no @struct or array"))

; ── the place ─────────────────────────────────────────────────────────
(let [gen (fn [draw]
            (let [n (draw 1001)]
              (when (> n 500) (error (too-big n)))
              (when (> n 100) (error (parse-error :junk n)))
              n))
      r (check:run gen (fn [_] true) :choices [545])]
  (assert (= [:generator [501] :too-big]
             [(r :failed-in) (r :choices) (get (r :error) :error)])
          "a generator's failure keeps its error too"))

(defn in-two-places [err]
  "The run from the case 545 of a generator that raises (ERR n) from 101 to
   499, and a property that raises it from 500 up."
  (check:run (fn [draw]
               (let [n (draw 1001)]
                 (when (< 100 n 500) (error (err n)))
                 n))
             (fn [n]
               (when (>= n 500) (error (err n)))
               true) :choices [545]))

(let [r (in-two-places too-big)]
  (assert (= [:property 500] [(r :failed-in) (r :value)])
          "one error raised in two places is two failures"))

(let [r (in-two-places (fn [n] (string n " is too big")))]
  (assert (= [:property 500] [(r :failed-in) (r :value)]) "and so is one string"))

; ── a case that passes ────────────────────────────────────────────────
(def source ((import "std/check/source") :errors ((import "std/check/errors"))))
(def case ((import "std/check/case")))

(defn passing []
  (case:run-case g (fn [_] true) (source:replay [0])))

(assert (= false (case:same? (passing) (passing)))
        "two cases that pass are no failure")

; ── the flaky replay ──────────────────────────────────────────────────
(var runs 0)
(defn raises-as [kind-of-run]
  "A property that raises the error (KIND-OF-RUN k) on its run K."
  (fn [_]
    (assign runs (+ runs 1))
    (error (kind-of-run runs))))

(let [r (check:run g
                   (raises-as (fn [k]
                                {:error (if (= k 1) :first :later)
                                 :message "raised"})) :choices [7] :shrinks 0)]
  (assert (= [:first true] [(get (r :error) :error) (r :flaky)])
          "a replay that raises another error is flaky"))

(assign runs 0)
(let [r (check:run g
                   (raises-as (fn [k]
                                {:error :steady :message (string "run " k)}))
                   :choices [7] :shrinks 0)]
  (assert (= false (r :flaky))
          "and a replay that raises the same error in other words is not"))

; ── the explanation ───────────────────────────────────────────────────
(def pair (check:tuple (check:int 0 100) (check:int 0 100)))

(let [r (check:run pair
                   (fn [[a b]]
                     (when (>= b 50)
                       (error {:error (if (= a 0) :at-zero :elsewhere)
                               :message "raised"}))
                     true) :choices [0 50] :explain 10)]
  (assert (= [[0 50] :at-zero] [(r :value) (get (r :error) :error)])
          "the shrunk case raises at zero")
  (assert (= [] (r :free))
          "a part whose variations raise another error is not free"))

(let [r (check:run pair
                   (fn [[a b]]
                     (when (>= b 50) (error (too-big a)))
                     true) :choices [0 50] :explain 10)]
  (assert (= [[0]] (r :free))
          "and a part whose variations raise the same error is"))

(println "check-kinds: all tests passed")
