(elle/epoch 22)
; audited: 2026-12-23
; std/check: the shrinker runs each candidate once, and a repeat does not count towards the cap.
; docs/stdlib/check/shrink.md
;
; The counter-factual: a shrinker that runs a repeat again keeps the same
; cases, so its result is right and only the candidates show the defect. The
; tests here read the candidates themselves, or a cap that repeats would fill.

(include-file "check/parts.lisp")

(defn shrunk [g prop choices]
  "[value candidates]: what the case CHOICES make shrinks to, under PROP over
   G, and the form of each candidate the shrinker ran, in order."
  (let [ran @[]
        logged (merge form
                      {:replay (fn [f]
                                 (push ran f)
                                 (form:replay f))})
        shrinker ((import "std/check/shrink") :form logged :source source
                   :case case :edits edits :pace pace)
        failure (case:run-case g prop (source:replay choices))
        r (shrinker:shrink g prop failure 1000)]
    (assert (r :minimal) "the shrinker finishes under the cap")
    [(r :value) (freeze ran)]))

; ── no candidate runs twice ───────────────────────────────────────────
(def small (gen:int 0 100))
(def nested (gen:array-of (gen:array-of small 20) 20))
(defn elements [xss]
  "How many elements the arrays of XSS hold."
  (fold + 0 (map length xss)))
(defn sum [xs]
  (fold + 0 xs))

; The zeros make most runs of elements equal, so most deletions repeat.
(def zeros (->array (map (fn [_] 0) (range 11))))

(each [why g prop choices smallest] in [["equal elements" nested
                                         (fn [xss] (<= (elements xss) 10))
                                         [1 11 ...zeros] [zeros]]
                                        ["a case that several sweeps shrink"
                                         nested
                                         (fn [xss] (<= (elements xss) 10))
                                         [3 5 9 8 7 6 5 0 7 1 2 3 4 5 6 7]
                                         [zeros]]
                                        ["values that share a sum"
                                         (gen:array-of small 6)
                                         (fn [xs] (< (sum xs) 90))
                                         [4 30 30 30 30] [90]]]
  (let [[v ran] (shrunk g prop choices)]
    (assert (= smallest v) (string why ": the result is the smallest"))
    (assert (not (empty? ran)) (string why ": some candidates ran"))
    (assert (= (length ran) (length (distinct ran)))
            (string why ": each candidate ran once"))))

; ── a repeat does not count towards the cap ───────────────────────────
; Each of the five bools is a draw of bound 2. The deletion of any one leaves
; the same sequence, and no other step has a candidate.
(var calls 0)
(defn never [_]
  "Fail, and count the call."
  (assign calls (+ calls 1))
  false)
(def five (gen:array-of (gen:bool) 5 :min 5))

(let [r (run:run five never :shrinks 1)]
  (assert (= [true 3] [(r :minimal) calls])
          "a cap of 1 lets the first case, one candidate and a replay run"))
(assign calls 0)
(let [r (run:run five never :shrinks 0)]
  (assert (= [false 2] [(r :minimal) calls])
          "and a cap of 0 stops the shrinker before that candidate"))

(println "check-repeats: all tests passed")
