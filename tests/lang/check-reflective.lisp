(elle/epoch 22)
; audited: 2026-12-21
; std/check: the :from of map and bind, check:reflective, and the check each takes from the way forward.
; docs/stdlib/check/reflect.md
;
; The counter-factual: a map that trusted its :from answers [6] for the 6 of
; a doubling map, and those choices replay to 12. A reflective that trusted
; its back hands a tuple too few choices, and the next part reads the wrong
; ones. So the tests here give a wrong :from and a wrong back, and ask for
; nil, or for the choices the replay drew.

(def check ((import "std/check")))

(include-file "check/helpers.lisp")

(def digit (check:int 0 9))

(defn replayed [g cs]
  "The value of the case of G whose draws answer the choices CS."
  (get (check:run g (fn [_] false) :choices cs :shrinks 0) :original))

; ── :from on map ──────────────────────────────────────────────────────
(def point
  (check:map (fn [[x y]] {:x x :y y}) (check:tuple digit digit)
             :from (fn [p] (when (struct? p) [(get p :x) (get p :y)]))))
(assert (= [3 4] (check:reflect point {:x 3 :y 4}))
        "map goes back through :from")
(assert (nil? (check:reflect point {:x 3 :y 40})) "g makes no 40")
(assert (nil? (check:reflect point {:x 3 :y 4 :z 5}))
        "(f u) is not the value: it has no :z")
(assert (nil? (check:reflect point 7)) ":from answers nil for another shape")
(assert (= [{:x 0 :y 0} {:x 0 :y 1} {:x 1 :y 0}] (check:enumerate point 1))
        "and the map draws as it did without :from")

(def twice (check:map (fn [n] (* 2 n)) digit :from (fn [v] v)))
(assert (nil? (check:reflect twice 6))
        "a wrong :from: 6 goes back to 6, and forward to 12")
(assert (= [0] (check:reflect twice 0)) "and it answers where it is right")

(def halves (check:map (fn [n] (* 2 n)) digit :from (fn [v] (bit/shr v 1))))
(assert (= [3] (check:reflect halves 6)) "the right :from")
(assert (nil? (check:reflect halves 7)) "7 goes back to 3, and forward to 6")
(assert (nil? (check:reflect halves 20))
        "20 goes back to 10, which g does not make")

(def boxed (check:map (fn [n] [n]) digit :from (fn [v] (get v 0))))
(assert (= [3] (check:reflect boxed [3])) "(f u) is identical to the value")
(assert (nil? (check:reflect boxed @[3]))
        "(f u) is an array, and the value is its mutable twin")

(let [failing (check:map inc digit
                         :from (fn [_] (error {:error :my-error :message "no"})))
      err (raises (fn [] (check:reflect failing 1)))]
  (assert (= :my-error (err :error)) "reflect raises what :from raises"))

; ── :from on bind ─────────────────────────────────────────────────────
(defn sized [from]
  "An array of 1 to 3 digits, whose length is drawn first, back through FROM."
  (check:bind (check:int 1 3) (fn [n] (check:array-of digit n :min n))
              :from from))

(def rows (sized (fn [xs] (when (array? xs) (length xs)))))
(assert (= [1 0 7 8] (check:reflect rows [7 8]))
        "the choices of u in g, then the choices of v in (f u)")
(assert (= [7 8] (replayed rows [1 0 7 8])) "and they replay to it")
(assert (nil? (check:reflect rows [7 8 9 1])) "g makes no 4")
(assert (nil? (check:reflect rows [7 80])) "(f u) makes no 80")
(assert (nil? (check:reflect rows 5)) ":from answers nil for another shape")
(assert (= [[0] [1] [0 0]] (check:enumerate rows 1))
        "and the bind draws as it did without :from")

(def threes (sized (fn [_] 3)))
(assert (nil? (check:reflect threes [7 8]))
        "a wrong :from: (f 3) makes no array of two")
(assert (= [2 0 7 8 9] (check:reflect threes [7 8 9]))
        "and it answers where it is right")

(let [bare (check:bind digit (fn [n] (fn [draw] n)) :from (fn [v] v))
      err (raises (fn [] (check:reflect bare 3)))]
  (assert (= :argument-error (err :error))
          "an (f u) that does not reflect raises")
  (assert (string/ends-with? (err :message) "got a function of draw")
          "in a message that names it")
  (assert (nil? (check:reflect bare 30)) "g makes no 30, so f is not called"))

(let [err (raises (fn []
                    (check:reflect (check:bind digit (fn [_] 3) :from (fn [v] v))
                                   3)))]
  (assert (string/contains? (err :message)
                            "bind: expected f to return a function, got 3")
          "an f that returns no function raises as it does forward"))

; ── bind and map together ─────────────────────────────────────────────
(defn search-tree [lo hi]
  "A generator of a search tree of the integers from LO to HI, or nil."
  (if (> lo hi)
    (check:constant nil)
    (check:one-of [(check:constant nil)
                   (check:bind (check:int lo hi)
                               (fn [x]
                                 (check:map (fn [[l r]] {:l l :x x :r r})
                                   (check:tuple (search-tree lo (- x 1))
                                     (search-tree (+ x 1) hi))
                                   :from (fn [t] [(t :l) (t :r)])))
                               :from (fn [t] (when (struct? t) (t :x))))])))

(def trees (search-tree 0 9))
(def t {:l {:l nil :x 1 :r nil} :x 4 :r {:l nil :x 7 :r nil}})
(assert (= [1 4 1 1 0 0 1 2 0 0] (check:reflect trees t)) "bind and map nest")
(assert (= t (replayed trees (check:reflect trees t))) "and replay to the tree")
(assert (nil? (check:reflect trees {:l {:l nil :x 8 :r nil} :x 4 :r nil}))
        "no case makes a tree with 8 left of 4")
(assert (nil? (check:reflect trees 5)) "or a value of another shape")
(assert (check:assert trees
                      (fn [v] (= v (replayed trees (check:reflect trees v))))
                      :depth 5 :trials 100)
        "each tree the generator makes reflects, and replays to itself")

; ── check:reflective ──────────────────────────────────────────────────
(defn evens [back]
  "The even integers from 0 to 98, back through BACK."
  (check:reflective (fn [draw] (* 2 (draw 50))) back))

(def even (evens (fn [v] (when (int? v) [(bit/shr v 1)]))))
(assert (= [21] (check:reflect even 42)) "back answers the choices")
(assert (= [0 2 4] (check:enumerate even 2))
        "and the generator draws as the function did")
(assert (nil? (check:reflect even 7)) "the choice 3 replays to 6")
(assert (nil? (check:reflect even 100))
        "the choice 50 is past the bound, and replays to 0")
(assert (nil? (check:reflect even "x")) "back answers nil")
(assert (nil? (check:reflect (evens (fn [_] [21])) 42.0))
        "the replay makes 42, which is = to 42.0 and not identical to it")

(assert (= [21] (check:reflect (evens (fn [_] [21 7 7])) 42))
        "the answer is what the replay drew, not what back said")
(assert (= [0] (check:reflect (evens (fn [_] [])) 0))
        "a draw past the end of back's choices answers 0, and is a choice")
(let [cs (check:reflect (evens (fn [_] @[21])) 42)]
  (assert (= [[21] :array] [cs (type-of cs)])
          "back can answer a mutable array, and reflect answers an immutable one"))

(assert (= [21 1] (check:reflect (check:tuple even (check:bool)) [42 true]))
        "a reflective part joins its choices to the next part's")
(assert (= [0 1]
           (check:reflect (check:tuple (evens (fn [_] [])) (check:bool))
                          [0 true])) "whole, though its back answered none")

(each bad in ["21" 21 [-2] [1.5] {:a 1}]
  (let [err (raises (fn [] (check:reflect (evens (fn [_] bad)) 42)))]
    (assert (= :argument-error (err :error))
            (string "reflect refuses the choices " bad " from back"))
    (assert (string/contains? (err :message)
                              "reflective: expected back to return nil or an array of choices")
            "in a message that names back")))

(def skipping
  (check:reflective (fn [draw]
                      (check:assume (> (draw 10) 4))
                      1) (fn [_] [0])))
(assert (nil? (check:reflect skipping 1)) "a replay that skips makes no value")
; A case that skips or raises has the value nil, so each is asked about nil.
(assert (nil? (check:reflect skipping nil)) "not even nil")
(def raising
  (check:reflective (fn [draw] (error {:error :bad :message "no"})) (fn [_] [])))
(assert (nil? (check:reflect raising 1)) "and neither does a replay that raises")
(assert (nil? (check:reflect raising nil)) "not even nil")

(println "check-reflective: all tests passed")
