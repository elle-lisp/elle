(elle/epoch 22)
; audited: 2026-12-21
; std/check: the splice that varies one generator call of a case, and the free parts a run reports after shrinking.
; docs/stdlib/check/explain.md
;
; The counter-factual: a variation that replaced a call's draws in place,
; keeping their count, moves every later draw when the call draws more, so
; the parts after it vary too and nothing looks free. A splice that counted a
; call that drew nothing would vary the wrong call. An explanation that
; compared generated functions by identity would find every case's value
; changed at the function, and call the whole value free. An explanation by
; random variations alone calls 3 free under (< n 3) over 0 to 1000, since a
; random value below 3 is rare.

(def check ((import "std/check")))
(include-file "check/parts.lisp")

(defn spans-of [g choices]
  "The spans of the calls G makes from a replay of CHOICES."
  (let [src (source:replay choices)]
    ((src :generate) g)
    ((src :spans))))

(defn spliced [g choices span answers]
  "The value G makes from a replay of CHOICES whose call at SPAN answers each
   of ANSWERS in turn, then 0."
  (let [@i 0
        choose (fn [n _]
                 (let [c (if (< i (length answers)) (get answers i) 0)]
                   (assign i (+ i 1))
                   c))
        src (source:splice choices (spans-of g choices) span choose)]
    ((src :generate) g)))

(def digit (fn [draw] (draw 10)))
(def digits (fn [draw] (draw digit 0 5)))
(def parts gen:tuple)

; ── the splice ────────────────────────────────────────────────────────
(assert (= [1 7 3] (spliced (parts digit digit digit) [1 2 3] [1 2] [7]))
        "the call at the span answers from the chooser, and the rest replay")
(assert (= [1 [4 4] 3]
           (spliced (parts digit digits digit) [1 0 3] [1 2] [2 4 4]))
        "a call that draws more does not move the draws after it")
(assert (= [1 [] 3] (spliced (parts digit digits digit) [1 2 5 6 3] [1 4] [0]))
        "nor does a call that draws less")

(def nested (parts (parts digit digit) digit))
(assert (= [[7 2] 3] (spliced nested [1 2 3] [0 1] [7 7 7]))
        "of the calls that start at one draw, the span names the innermost")
(assert (= [[7 7] 3] (spliced nested [1 2 3] [0 2] [7 7 7])) "or one around it")

(assert (= [:k 7 2] (spliced (parts (fn [_] :k) digit digit) [1 2] [0 1] [7]))
        "a call that returns before it draws is not the call the span names")

; ── what run reports ──────────────────────────────────────────────────
(def pair (check:tuple (check:int 0 100) (check:int 0 100)))
(defn second-under-50 [[a b]]
  (< b 50))

(let [r (check:run pair second-under-50 :explain 10)]
  (assert (= [0 50] (r :value)) "the shrunk case")
  (assert (= [[0]] (r :free)) "the first part does not matter, the second does")
  (assert (= (r :free) (get (check:run pair second-under-50 :explain 10) :free))
          "and a second run explains the same way"))

(assert (= [] (get (check:run pair second-under-50) :free))
        "run explains nothing by default")
(assert (= []
           (get (check:run pair (fn [[a b]] (not (= a b))) :explain 10) :free))
        "each part of an equal pair matters")
(assert (= [[]]
           (get (check:run (check:int 0 9) (fn [_] false) :explain 10) :free))
        "a case that fails on every value is free as a whole")

(let [r (check:run (check:int 0 1000) (fn [n] (< n 3)) :explain 10)]
  (assert (= [3 []] [(r :value) (r :free)])
          "a value whose simplest value passes is not free"))

(let [r (check:run (check:tuple (check:int 0 100) (check:int 0 1000))
                   (fn [[a b]] (< b 3)) :explain 10)]
  (assert (= [[0 3] [[0]]] [(r :value) (r :free)])
          "nor is a part, though its random variations seldom pass"))

(let [r (check:run (check:tuple (check:array-of (check:int 0 9) 4 :min 1)
                                (check:int 0 100)) second-under-50 :explain 10)]
  (assert (= [[[0] 50] [[0]]] [(r :value) (r :free)])
          "a free array is one part, and its elements are not named again"))

; The first part moves both values, and every such case fails, but the second
; part moves the sum alone, and some of those pass.
(let [summed (check:map (fn [[a b]] [a (+ a b)]) pair)
      r (check:run summed second-under-50 :explain 10)]
  (assert (= [0 50] (r :value)) "the shrunk case of a mapped pair")
  (assert (= [] (r :free))
          "a part is not free above the path of a part that is not"))

(let [with-f (check:tuple (check:function (check:int 0 100)) (check:int 0 100))
      r (check:run with-f (fn [[f x]] (< (f x) 50)) :explain 10)]
  (assert (= [[1]] (r :free))
          "a generated function is never a difference, and its answers no part"))

(let [g (fn [draw]
          (let [n (draw 1001)]
            (when (> n 4) (error {:error :bad-draw :message "bad"}))
            n))]
  (assert (= [] (get (check:run g (fn [_] true) :explain 10) :free))
          "a case that failed in the generator has no value to explain"))

; ── assert marks each free part ───────────────────────────────────────
(let [[ok? err] (protect (check:assert pair second-under-50))]
  (assert (string/contains? (err :message) "fails on [_ 50]")
          "assert explains by default, and prints a free part as _")
  (assert (= [0 50] (err :value)) "the error's value is the case itself"))

(let [[ok? err] (protect (check:assert (check:int 0 9) (fn [_] false)))]
  (assert (string/contains? (err :message) "fails on _,")
          "a free whole value prints as _"))

(let [[ok? err] (protect (check:assert (check:int 0 1000) (fn [n] (< n 3))))]
  (assert (string/contains? (err :message) "fails on 3,")
          "a value whose simplest value passes prints as itself"))

(let [[ok? err] (protect (check:assert pair second-under-50 :explain 0))]
  (assert (string/contains? (err :message) "fails on [0 50]")
          "and :explain 0 prints the case as it is"))

(println "check-explain: all tests passed")
