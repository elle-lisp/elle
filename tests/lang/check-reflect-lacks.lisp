(elle/epoch 22)
; audited: 2026-12-21
; std/check: the generators that do not reflect, the part each error names, and the arguments reflect refuses.
; docs/stdlib/check/reflect.md
; docs/stdlib/check/arguments.md
;
; The counter-factual: a reflect that looked for a way back only where the
; value led answers [0] for a one-of whose first generator makes the value,
; and raises for the next value. So each test here asks about a value of
; three kinds, and one of them is a value the first part makes.

(def check ((import "std/check")))

(include-file "check/helpers.lisp")

(def digit (check:int 0 9))
(def opaque (check:map inc digit))

(defn lacks [g what why]
  "Assert that reflect refuses G for a value of any kind, and names WHAT."
  (each v in [0 nil [0 0]]
    (let [err (raises (fn [] (check:reflect g v)))]
      (assert (= :argument-error (err :error)) why)
      (assert (= (string "reflect: expected a generator that reflects, got "
                         what) (err :message)) (string why ", by name")))))

(defn refused [why f said]
  "Assert that F raises :argument-error, in a message that contains SAID."
  (let [err (raises f)]
    (assert (= :argument-error (err :error)) why)
    (assert (string/contains? (err :message) said)
            (string why ", in a message that says " said))))

; ── the parts with no way back ────────────────────────────────────────
(lacks opaque "a map without :from" "a map without :from does not reflect")
(lacks (check:bind digit (fn [_] digit)) "a bind without :from"
       "nor does a bind without :from")
(lacks (check:function digit) "check:function" "nor a generated function")
(lacks (fn [draw] (draw 3)) "a function of draw" "nor a function of draw")
(lacks (check:value :leaf opaque) "a map without :from"
       "nor check:value over a leaf that does not reflect")

; ── a generator built from one ────────────────────────────────────────
(lacks (check:tuple digit opaque (check:function digit)) "a map without :from"
       "a tuple names its first part that does not reflect")
(lacks (check:one-of [(check:constant 0) (check:function digit)])
       "check:function" "a one-of raises, though its first generator makes 0")
(lacks (check:array-of opaque 2) "a map without :from" "an array-of")
(lacks (check:filter odd? opaque) "a map without :from" "a filter")
(lacks (check:map inc (check:function digit) :from dec) "check:function"
       "a map with :from, over a part that does not reflect")
(lacks (check:bind (check:function digit) (fn [_] digit) :from (fn [v] v))
       "check:function" "a bind with :from, over a g that does not reflect")
(lacks (check:struct {:a opaque}) "a map without :from" "a struct")
(lacks (check:unique opaque 2) "a map without :from" "a unique")
(lacks (check:set-of opaque 2) "a map without :from" "a set-of")
(lacks (check:recursive digit (fn [t] (check:function t)) 1) "check:function"
       "a recursive whose extend does not reflect")
(lacks (check:recursive opaque (fn [t] (check:tuple t t)) 1)
       "a map without :from" "and one whose leaf does not")

; ── a generator that does ─────────────────────────────────────────────
(assert (= [0] (check:reflect (check:one-of [(check:constant 0) digit]) 0))
        "a one-of whose every generator reflects answers")
(assert (= [1]
           (check:reflect (check:reflective (fn [draw] (draw 3)) (fn [v] [v])) 1))
        "and so does a function of draw that check:reflective made")

; ── arguments ─────────────────────────────────────────────────────────
(refused "reflect refuses a generator that is not a function"
         (fn [] (check:reflect 3 0))
         "reflect: expected g to be a function, got 3")
(refused "reflective refuses a g that is not a function"
         (fn [] (check:reflective 3 (fn [v] nil)))
         "reflective: expected g to be a function, got 3")
(refused "and a back" (fn [] (check:reflective digit 3))
         "reflective: expected back to be a function, got 3")
(refused "map refuses a :from that is not a function"
         (fn [] (check:map inc digit :from 3))
         "map: expected :from to be a function, got 3")
(refused "and so does bind" (fn [] (check:bind digit (fn [_] digit) :from 3))
         "bind: expected :from to be a function, got 3")

(println "check-reflect-lacks: all tests passed")
