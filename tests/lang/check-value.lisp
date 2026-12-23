(elle/epoch 22)
; audited: 2026-12-21
; std/check: the value each choice sequence of `check:value` makes, what a sample holds, and how a value shrinks.
; docs/stdlib/check/data.md
; docs/stdlib/check/arguments.md
;
; The counter-factual: `=` holds a container equal to its mutable twin, so a
; test that compares values passes a generator that makes no mutable kind.
; Each test here compares the name of the type beside the value.

(def check ((import "std/check")))
(include-file "check/parts.lisp")
(include-file "check/helpers.lisp")

(def anything (check:value))
(def sevens (check:value :leaf (check:constant 7)))
(def wide (check:value :size 5))
(def bare (check:value :size 0))
(def most (- (bit/shl 1 62) 1))
(def least-int (- (bit/shl 1 61)))

(defn typed [v]
  "The name of V's type, then V."
  [(type-of v) v])

(defn made [choices g]
  "The typed value G makes from a replay of CHOICES."
  (typed (g ((source:replay choices) :draw))))

; ── the value each choice sequence makes ──────────────────────────────
(assert (= [nil false true 0 [] [nil] ()] (check:enumerate anything 2))
        "the enumeration: the first leaves, then the first containers")
(assert (= [nil false] (check:enumerate (check:value :depth 0) 1))
        "at depth 0 a value is a leaf")
(assert (= [7 [] [7] ()] (check:enumerate sevens 2))
        ":leaf replaces the leaf, and the containers hold its values")

(assert (= [:nil :boolean :integer :float :string :keyword :bytes :symbol
            :@string :@bytes :nil]
           (map (fn [i] (first (made [0 i] anything))) (->array (range 11))))
        "the kinds of leaf in the order of their choices, and no kind more")
(assert (= [:array :list :struct :set :@array :@struct :@set :array]
           (map (fn [i] (first (made [1 i] anything))) (->array (range 8))))
        "the kinds of container in the order of their choices, and no kind more")
(assert (= '[a b c x y z foo bar a]
           (map (fn [i] (get (made [0 7 i] anything) 1)) (->array (range 9))))
        "the symbols in the order of their choices, and no symbol more")
(assert (= 0x7ff8000000000000
           (math/f64-bits (get (made [0 3 2048 1 0 0] anything) 1)))
        "a float is a float of any bit pattern, a NaN among them")

(each [choices g v what] in [[[0 2 most] anything least-int
                              "the last integer is -2^61"]
                             [[0 2 (- most 2)] anything (- -1 least-int)
                              "and the last above 0 is 2^61 less one"]
                             [[0 4 3] anything "aaa"
                              "a string holds :size clusters"]
                             [[0 4 4] anything "" "and no more"]
                             [[0 5 2] anything :aaa
                              "a keyword holds :size letters"]
                             [[0 5 3] anything :a "and no more"]
                             [[0 5 4] wide :aaaaa "also at a :size of 5"]
                             [[0 5 1] bare :a "and one letter at a :size of 0"]
                             [[0 6 3] anything (bytes 0 0 0)
                              "bytes hold :size bytes"]
                             [[0 6 4] anything (bytes) "and no more"]
                             [[0 8 1] anything (thaw "a")
                              "an @string is a string thawed"]
                             [[0 9 1] anything (thaw (bytes 0))
                              "and @bytes are bytes thawed"]
                             [[1 0 3] anything [nil nil nil]
                              "an array holds :size values"]
                             [[1 0 4] anything [] "and no more"]
                             [[1 0 5] wide [nil nil nil nil nil]
                              "also at a :size of 5"]
                             [[1 0 1] bare [] "and none at a :size of 0"]
                             [[1 1 1] sevens (list 7) "a list of one value"]
                             [[1 2 1] sevens {:a 7}
                              "a struct draws a keyword, then its value"]
                             [[1 2 1 0 1] sevens {:b 7} "the key's letter"]
                             [[1 2 1 4] wide {:aaaaa nil}
                              "and the key holds 1 to :size letters"]
                             [[1 3 2] sevens |7|
                              "a set that drew 7 twice holds it once"]
                             [[1 4 1] sevens @[7] "an @array is an array thawed"]
                             [[1 5 1] sevens @{:a 7} "an @struct likewise"]
                             [[1 6 2] sevens (thaw |7|) "and an @set"]
                             [[1 0 1 1 0 1] sevens [[7]] "two levels"]
                             [[1 0 1 1 0 1 1 1 1] anything [[true]]
                              "at the default :depth the third level is a leaf"]]
  (assert (= (typed v) (made choices g)) (string choices ": " what)))

; ── how a value shrinks ───────────────────────────────────────────────
(each seed in [0 1 2 3 4]
  (let [r (check:run anything (fn [v] (not (= :@set (type-of v)))) :depth 0
                     :seed seed)]
    (assert (= [(typed (thaw ||)) [1 6 0]] [(typed (r :value)) (r :choices)])
            (string "seed " seed ": an @set shrinks to the one with no member"))))

; An array that holds a struct whose value at :a is a NaN.
(let [r (check:run anything (fn [v] (= v v))
                   :choices [1 0 1 1 2 1 0 0 0 3 2048 1 0 0])]
  (assert (= [:array :struct]
             (map type-of [(r :original) (get (r :original) 0)]))
          "the case starts as a NaN two levels deep")
  (assert (nan? (r :value)) "and ends as a NaN")
  (assert (= [0 3 2048 1 0 0] (r :choices))
          "a value not equal to itself shrinks to the simplest NaN alone"))

; ── arguments ─────────────────────────────────────────────────────────
(each [f why] in [[(fn [] (check:value :depth -1))
                   "value refuses a :depth below 0"]
                  [(fn [] (check:value :depth 1.5))
                   "and a :depth that is not an integer"]
                  [(fn [] (check:value :size -1)) "and a :size below 0"]
                  [(fn [] (check:value :size "x"))
                   "and a :size that is not an integer"]
                  [(fn [] (check:value :leaf 3))
                   "and a :leaf that is not a function"]]
  (let [err (raises f)]
    (assert (= :argument-error (err :error)) why)
    (assert (string/starts-with? (err :message) "value: ")
            "the message names value")))

; ── no capability, and the submodule ──────────────────────────────────
(let [r (check:run anything (fn [_] true) :trials 200
                   :deny |:io :exec :ffi :ambient|)]
  (assert (r :passed) "the generator of values needs no capability"))

(assert (= (map typed (check:enumerate anything 3))
           (map typed (run:enumerate (value:value) 3)))
        "the value submodule makes what the module makes")

(println "check-value: all tests passed")
