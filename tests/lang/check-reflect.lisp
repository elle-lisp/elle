(elle/epoch 22)
; audited: 2026-12-21
; std/check: the choices each generator answers for a value, and the values it answers none for.
; docs/stdlib/check/reflect.md
;
; The counter-factual: a way back that answers choices for a value its
; generator does not make passes a test that asks only for choices. So each
; test here names the choices, replays them, and names values near the first
; that the generator does not make. A value is near another when = holds the
; two equal and identical? does not: a mutable twin, a float for an integer.

(def check ((import "std/check")))

(defn replayed [g cs]
  "The value of the case of G whose draws answer the choices CS."
  (get (check:run g (fn [_] false) :choices cs :shrinks 0) :original))

(defn reflects [g v cs why]
  "Assert that G answers the choices CS for V, and that CS replays to V."
  (assert (= cs (check:reflect g v)) why)
  (assert (identical? v (replayed g cs))
          (string why ", and the choices replay to it")))

(defn makes-none [g vs why]
  "Assert that G answers nil for each value of VS."
  (each v in vs
    (assert (nil? (check:reflect g v)) (string why ": " v))))

; ── the generators that draw once ─────────────────────────────────────
(reflects (check:constant 7) 7 [] "a constant draws nothing")
(makes-none (check:constant 7) [8 7.0 nil "7"]
            "a constant makes its value alone")
(makes-none (check:constant [1]) [@[1] [1.0]]
            "a constant makes no twin of its value")
(def nan (/ 0.0 0.0))
(assert (= [] (check:reflect (check:constant nan) nan))
        "a NaN answers the choices of a NaN of the same bits")
(assert (= :array (type-of (check:reflect (check:constant 7) 7)))
        "the choices are an immutable array")

(reflects (check:bool) false [0] "false is choice 0")
(reflects (check:bool) true [1] "true is choice 1")
(makes-none (check:bool) [nil 0 1 "true"] "bool makes a boolean alone")

(def around (check:int -5 5))
(each [v c] in [[0 0] [1 1] [-1 2] [5 9] [-5 10]]
  (reflects around v [c] (string "the integer " v " is choice " c)))
(reflects (check:int 3 7) 5 [2] "a range above 0 counts up from lo")
(reflects (check:int -7 -3) -5 [2] "a range below 0 counts down from hi")
(reflects (check:int -2 5) 4 [6] "past the shorter side the choices run on")
(reflects (check:int -5 2) -4 [6] "down the longer side when it is below 0")
(reflects (check:int -2 5) -2 [4] "and the shorter side alternates to its end")
(makes-none around [6 -6 1.5 "1" nil] "int makes an integer of its range alone")

(def letters (check:element [:a :b :a :c]))
(reflects letters :b [1] "an element is its index")
(reflects letters :a [0] "the first of two equal elements")
(makes-none letters [:d "a" nil] "element makes an element of xs alone")
(def zeros (check:element [0.0 -0.0 [2]]))
(reflects zeros -0.0 [1] "an element is found by identical?, not by =")
(makes-none zeros [0 @[2]] "so element makes no twin of an element")

; ── the generators that take generators ───────────────────────────────
(def mixed (check:one-of [around (check:constant 5) (check:constant :x)]))
(reflects mixed 5 [0 9] "one-of takes the first generator that makes the value")
(reflects mixed :x [2] "and passes each generator that does not")
(makes-none mixed [6 :y nil] "one-of makes what one of its generators makes")
(assert (= [0 9]
           (check:reflect (check:one-of [around (check:constant 5)]
                                        :weights [1 9]) 5))
        "weights change no choice")

(def digits (check:array-of around 4 :min 1))
(reflects digits [3 -2 0] [2 5 4 0] "the length less min, then each element")
(reflects digits [0] [0 0] "the shortest array")
(makes-none digits [[] [0 0 0 0 0] [3 9] "30" 3 nil]
            "array-of makes an array of min to max values of g alone")
(makes-none digits [@[3 -2 0] [3.0 -2 0]]
            "array-of makes no mutable array, and no float for an integer")

(def pair (check:tuple around (check:bool)))
(reflects pair [-1 true] [2 1] "each part of a tuple in order")
(makes-none pair [[-1] [-1 true 0] [true -1] @[-1 true] 3 nil]
            "tuple makes one value of each generator alone")
(reflects (check:tuple) [] [] "an empty tuple draws nothing")

; A filter that asked pred first would raise on "x": odd? takes a number.
(def odds (check:filter odd? (check:int 0 9)))
(reflects odds 3 [3] "a value the filter keeps")
(makes-none odds [4 11 "x"] "filter makes a value of g that pred keeps alone")

(def rows (check:array-of (check:tuple around odds) 2))
(reflects rows [[1 3] [-1 9]] [2 1 3 2 9] "parts nest")

; ── the generators of data ────────────────────────────────────────────
(reflects (check:bytes 3) (bytes 1 255) [2 1 255]
          "bytes are the array of their integers")
(makes-none (check:bytes 3) [(bytes 1 2 3 4) (@bytes 1 2) [1 2] "ab" nil]
            "bytes makes bytes of min to max alone")

(def point (check:struct {:x (check:int 0 9) :on (check:bool)}))
(let [cs (check:reflect point {:x 4 :on true})]
  (assert (= [1 4] (sort cs)) "a struct is one choice for each key's value")
  (assert (= {:x 4 :on true} (replayed point cs)) "and they replay to it"))
(makes-none point
            [{:x 4} {:x 4 :on true :z 0} {:x 40 :on true} @{:x 4 :on true}
             [4 true] nil] "struct makes a struct of the keys of shape alone")

(def few (check:unique (check:int 0 9) 3))
(reflects few [1 0] [2 1 0] "unique draws as array-of")
(makes-none few [[1 1] [0 1 2 3] [10] @[1 0] 3]
            "unique makes no array that holds a value twice")

(def members (check:set-of (check:int 0 9) 3))
(let [cs (check:reflect members |0 7|)]
  (assert (= 3 (length cs)) "a set is a length and one choice for each member")
  (assert (= |0 7| (replayed members cs)) "and they replay to it"))
(makes-none members [[0 7] |0 1 2 3| |10| @|0 7| nil]
            "set-of makes a set of min to max values of g alone")

(def tree (check:recursive (check:int 0 9) (fn [t] (check:tuple t t)) 1))
(reflects tree 3 [0 3] "a leaf at the top level")
(reflects tree [1 2] [1 0 1 0 2]
          "a level, then the one choice of each leaf below")
(makes-none tree [[[1 2] 3] [1] 10] "recursive makes no value deeper than depth")

; ── every value a generator makes ─────────────────────────────────────
(def all-kinds
  (check:tuple rows mixed letters point few members (check:bytes 2) tree odds))
(assert (check:assert all-kinds
                      (fn [v]
                        (identical? v
                                    (replayed all-kinds
                                      (check:reflect all-kinds v)))) :depth 3
                      :trials 200)
        "each value of the library's generators reflects, and replays to itself")

(println "check-reflect: all tests passed")
