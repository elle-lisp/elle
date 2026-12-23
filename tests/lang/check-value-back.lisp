(elle/epoch 22)
; audited: 2026-12-21
; std/check: the choices check:value answers for a value of each kind, and the values it answers none for.
; docs/stdlib/check/reflect.md
; docs/stdlib/check/data.md
;
; The counter-factual: a kind that went back from any value = to one it
; makes answers the case of an array for a mutable array, and a replay of
; that case makes the immutable twin. So each test here names the kind a
; value goes back to, by its choice, and compares the replay with identical?.

(def check ((import "std/check")))

(include-file "check/helpers.lisp")

(defn replayed [g cs]
  "The value of the case of G whose draws answer the choices CS."
  (get (check:run g (fn [_] false) :choices cs :shrinks 0) :original))

(defn goes-back [g v kind why]
  "Assert that G answers a case for V that starts with the choices KIND, and
   that the case replays to V. KIND is two choices: 0 for a leaf or 1 for a
   container, then which one."
  (let [cs (check:reflect g v)]
    (assert (= kind (slice cs 0 2)) why)
    (assert (identical? v (replayed g cs))
            (string why ", and the choices replay to it"))))

(defn makes-none [g vs why]
  "Assert that G answers nil for each value of VS."
  (each v in vs
    (assert (nil? (check:reflect g v)) (string why ": " (type-of v)))))

(def anything (check:value))
(def nan (math/f64-from-bits 0x7ff8000000000000))

; ── a leaf of each kind ───────────────────────────────────────────────
(assert (= [0 0] (check:reflect anything nil)) "nil is the first leaf")
(assert (= [0 2 9] (check:reflect anything 5)) "an integer is its one choice")
(goes-back anything true [0 1] "a boolean")
(goes-back anything -0.0 [0 3] "a float, by its bits")
(goes-back anything nan [0 3] "a NaN")
(goes-back anything "a\r\n" [0 4] "a string")
(goes-back anything :abc [0 5] "a keyword")
(goes-back anything (bytes 0 255) [0 6] "bytes")
(goes-back anything 'foo [0 7] "a symbol")
(goes-back anything @"ab" [0 8] "a mutable string is a kind of its own")
(goes-back anything (@bytes 1 2) [0 9] "and so are mutable bytes")

; ── a container of each kind ──────────────────────────────────────────
(goes-back anything [1 "a"] [1 0] "an array")
(goes-back anything (list 1 nil) [1 1] "a list")
(goes-back anything () [1 1] "the empty list")
(goes-back anything {:a 1 :b [2]} [1 2] "a struct")
(goes-back anything |1 :a| [1 3] "a set")
(goes-back anything @[1 "a"] [1 4] "a mutable array")
(goes-back anything @{:a 1} [1 5] "a mutable struct")
(goes-back anything @|1 :a| [1 6] "a mutable set")
(assert (= [[1 0 1 0 2 1] [1 4 1 0 2 1]]
           [(check:reflect anything [1]) (check:reflect anything @[1])])
        "an array and its mutable twin differ in one choice, the kind")

; ── kinds at every level ──────────────────────────────────────────────
(goes-back anything [@[nan] {:k @"s"}] [1 0]
           "a mutable value inside an immutable one keeps its kind")
(goes-back anything @{:a (list @"s" (@bytes 7))} [1 5]
           "and a mutable leaf two levels down")
(makes-none anything
            [[[[1]]] [1 2 3 4] "abcd" :abcd :A (bit/shl 1 61) 'other (box 1)
             (fn [] 1) {"k" 1} {:a 1 :b 2 :c 3 :d 4}]
            "check:value makes no value past its depth, its size or its kinds")

; ── :depth, :size and :leaf ───────────────────────────────────────────
(def flat (check:value :depth 0))
(assert (= [0 2 9] (check:reflect flat 5)) "depth 0 draws its one level")
(makes-none flat [[] ()] "and holds no container")
(goes-back (check:value :depth 3 :size 1) [[[1]]] [1 0] "three levels of one")
(def sevens (check:value :leaf (check:constant 7)))
(assert (= [[0] [1 0 2 0 0]]
           [(check:reflect sevens 7) (check:reflect sevens [7 7])])
        "a leaf of your own goes back as its generator does")
(makes-none sevens [8 [8] nil] "and the default leaf is gone")
(let [err (raises (fn []
                    (check:reflect (check:value
                                     :leaf (check:map inc (check:int 0 9))) 1)))]
  (assert (string/ends-with? (err :message) "got a map without :from")
          "a leaf that does not reflect is named"))

; ── every value the generator makes ───────────────────────────────────
(assert (check:assert anything
                      (fn [v]
                        (let [cs (check:reflect anything v)]
                          (and cs (identical? v (replayed anything cs)))))
                      :trials 500)
        "each value of any kind reflects, and replays to itself")

; ── an example of a run ───────────────────────────────────────────────
(let [r (check:run anything (fn [v] (= v v)) :examples [{:a [1 nan]}])]
  (assert (= [:example [0 3 2048 1 0 0]] [(r :origin) (r :choices)])
          "a value that holds a NaN is an example, and shrinks to the NaN"))

(println "check-value-back: all tests passed")
