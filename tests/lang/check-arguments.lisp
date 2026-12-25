(elle/epoch 22)
; audited: 2026-12-24
; std/check: each argument a call refuses with :argument-error, and the values at the edge of what it takes.
; docs/stdlib/check/arguments.md
;
; The counter-factual: a :seed that is not an integer reaches the stream and
; raises inside the first random case, so the run reports a failure in the
; generator. A test that asked only that the run fail would pass. So each
; test here names :argument-error, and the call and argument its message
; names.

(def check ((import "std/check")))

(include-file "check/helpers.lisp")

(def digit (check:int 0 9))
(defn holds [_]
  true)

(defn refused [why f said]
  "Assert that F raises :argument-error, in a message that contains SAID."
  (let [err (raises f)]
    (assert (= :argument-error (err :error)) why)
    (assert (string/contains? (err :message) said)
            (string why ", in a message that says " said))))

; ── run and assert ────────────────────────────────────────────────────
(each [k v] in [[:depth -1] [:depth 1.5] [:trials -1] [:trials "x"] [:skips -1]
                [:skips "x"] [:explain -1] [:explain "x"] [:pairs -1]
                [:pairs "x"]]
  (refused (string "run refuses " k " " v) (fn [] (check:run digit holds k v))
           (string "run: expected :" k " to be an integer of 0 or more"))
  (refused (string "assert refuses " k " " v)
           (fn [] (check:assert digit holds k v))
           (string "assert: expected :" k " to be an integer of 0 or more")))

(each v in ["x" 1.5]
  (refused (string "run refuses the seed " v)
           (fn [] (check:run digit holds :seed v))
           "run: expected :seed to be an integer"))

(refused "run refuses a generator that is not a function"
         (fn [] (check:run 3 holds)) "run: expected g to be a function, got 3")
(refused "and a property that is not a function" (fn [] (check:run digit 3))
         "run: expected prop to be a function, got 3")
(refused "a struct is callable, but it is not a property"
         (fn [] (check:run digit {:a 1})) "prop to be a function")
(refused "assert refuses them too" (fn [] (check:assert [1] holds))
         "assert: expected g to be a function")

(let [r (check:run digit holds :depth 0 :pairs 0 :trials 0 :skips 0 :seed -5)]
  (assert (= [true 1] [(r :passed) (r :cases)])
          "run takes counts of 0 and a negative seed"))

(each v in [|:no-such-cap| [:io] :io "io"]
  (refused (string "run refuses the :deny " v)
           (fn [] (check:run digit holds :deny v))
           "run: expected :deny to be a set")
  (refused (string "assert refuses the :deny " v)
           (fn [] (check:assert digit holds :deny v))
           "assert: expected :deny to be a set"))

(assert (get (check:run digit holds :deny nil :depth 0 :trials 0) :passed)
        "run takes a nil :deny")
(assert (get (check:run digit holds :deny || :depth 0 :trials 0) :passed)
        "and an empty set")

; ── enumerate and sample ──────────────────────────────────────────────
(each depth in [-1 1.5 "x"]
  (refused (string "enumerate refuses the depth " depth)
           (fn [] (check:enumerate digit depth))
           "enumerate: expected depth to be an integer of 0 or more"))
(refused "enumerate refuses a generator that is not a function"
         (fn [] (check:enumerate 3 2)) "enumerate: expected g to be a function")
(assert (= [0] (check:enumerate digit 0)) "enumerate takes a depth of 0")

(each count in [-1 "x"]
  (refused (string "sample refuses the count " count)
           (fn [] (check:sample digit :count count))
           "sample: expected :count to be an integer of 0 or more"))
(refused "sample refuses a seed that is not an integer"
         (fn [] (check:sample digit :seed "x"))
         "sample: expected :seed to be an integer")
(refused "sample refuses a generator that is not a function"
         (fn [] (check:sample 3)) "sample: expected g to be a function")
(assert (= [] (check:sample digit :count 0)) "sample takes a count of 0")
(assert (= 3 (length (check:sample digit :seed -1 :count 3)))
        "and a negative seed")

; ── the generators ────────────────────────────────────────────────────
(each [lo hi] in [[5 1] [0 1.5] [(- (bit/shl 1 62)) (bit/shl 1 62)]]
  (refused (string "int refuses " lo " to " hi) (fn [] (check:int lo hi))
           "int: "))

(each xs in [[] "abc" '(1 2) nil]
  (refused (string "element refuses " xs) (fn [] (check:element xs))
           "element: expected a non-empty array"))

(each gens in [[] [1 2] [digit 3] "ab"]
  (refused (string "one-of refuses " gens) (fn [] (check:one-of gens))
           "one-of: expected a non-empty array of generators"))

(refused "array-of refuses a generator that is not a function"
         (fn [] (check:array-of 3 2)) "array-of: expected g to be a function")
(refused "and a max below 0" (fn [] (check:array-of digit -1))
         "array-of: expected 0 <= min <= max")
(refused "and a min above the max" (fn [] (check:array-of digit 2 :min 3))
         "array-of: expected 0 <= min <= max")

(refused "tuple refuses a part that is not a function"
         (fn [] (check:tuple digit 3))
         "tuple: expected each generator to be a function, got 3")
(refused "map refuses an f that is not a function" (fn [] (check:map 3 digit))
         "map: expected f to be a function, got 3")
(refused "and a g" (fn [] (check:map inc 3))
         "map: expected g to be a function, got 3")
(refused "bind refuses a g that is not a function"
         (fn [] (check:bind 3 (fn [_] digit)))
         "bind: expected g to be a function, got 3")
(refused "and an f" (fn [] (check:bind digit 3))
         "bind: expected f to be a function, got 3")
(refused "filter refuses a pred that is not a function"
         (fn [] (check:filter 3 digit))
         "filter: expected pred to be a function, got 3")
(refused "and a g" (fn [] (check:filter odd? 3))
         "filter: expected g to be a function, got 3")
(refused "function refuses a g that is not a function"
         (fn [] (check:function 3)) "function: expected g to be a function")

(refused "codepoint refuses a class that is not a keyword"
         (fn [] (check:codepoint :cr "lf"))
         "codepoint: expected each class to be a keyword, got lf")
(each class in [:no-such-class :ascii]
  (refused (string "codepoint refuses " class ", which is no break class")
           (fn [] (check:codepoint class))
           (string "codepoint: expected each class to be a break class, got "
                   class)))
(assert (= ["a"] (check:enumerate (check:grapheme) 0)) "a case draws text")
(refused "and codepoint still refuses :ascii" (fn [] (check:codepoint :ascii))
         "codepoint: expected each class to be a break class, got ascii")

(assert (= [1 2 3] (check:enumerate (check:map inc (check:element [0 1 2])) 2))
        "a native function is a function")

; ── what a case raises ────────────────────────────────────────────────
(let [r (check:run (check:bind digit (fn [_] 3)) holds)]
  (assert (= :generator (r :failed-in))
          "bind's f that returns no function fails the case in the generator")
  (assert (= :argument-error (get (r :error) :error)) "with :argument-error")
  (assert (string/contains? (get (r :error) :message)
                            "bind: expected f to return a function, got 3")
          "in a message that names what f returned"))

(refused "a repeated draw refuses a generator that is not a function"
         (fn [] (check:enumerate (fn [draw] (draw 3 0 2)) 0))
         "draw: expected g to be a function, got 3")

(println "check-arguments: all tests passed")
