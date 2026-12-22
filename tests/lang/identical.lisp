(elle/epoch 22)
; audited: 2026-12-21
; identical? holds two values identical when their types and contents agree at every depth, a float by its bits.
; docs/types.md
;
; The counter-factual: a relation that compared contents alone held [1]
; identical to @[1]. So each collection meets its mutable twin here, at the
; top and inside each kind of container, beside a value of its own type that
; was built apart.

(def nan (/ 0.0 0.0))

; ── numbers ───────────────────────────────────────────────────────────
(assert (identical? 1 1) "an integer is identical to itself")
(assert (not (identical? 1 1.0)) "identical? does not coerce a number")
(assert (identical? nan nan) "a float compares by its bits, so NaN is NaN")
(assert (not (identical? -0.0 0.0)) "and the two zeros differ")
(assert (not (identical? [1] [1.0])) "no coercion inside a collection")
(assert (identical? [nan] [nan]) "and bits inside a collection")

; ── a collection and its mutable twin ─────────────────────────────────
(defn twins [frozen thawed]
  "Assert what identical? holds of the collection FROZEN and of THAWED, its
   mutable twin."
  (let [kind (string (type-of frozen))]
    (assert (= frozen thawed) (string kind ": = holds the twins equal"))
    (assert (not (identical? frozen thawed))
            (string kind ": the twins are not identical"))
    (assert (not (identical? thawed frozen)) (string kind ": in either order"))
    (assert (identical? thawed (thaw frozen))
            (string kind ": two mutable values built apart are identical"))
    (assert (identical? frozen (freeze thawed))
            (string kind ": and so are two immutable ones"))
    (assert (not (identical? [frozen] [thawed]))
            (string kind ": the twins differ inside an array"))
    (assert (not (identical? @[frozen] @[thawed]))
            (string kind ": inside a mutable array"))
    (assert (not (identical? (list frozen) (list thawed)))
            (string kind ": inside a list"))
    (assert (not (identical? {:k frozen} {:k thawed}))
            (string kind ": inside a struct"))
    (assert (not (identical? @{:k frozen} @{:k thawed}))
            (string kind ": inside a mutable struct"))
    (assert (not (identical? (box frozen) (box thawed)))
            (string kind ": inside a box"))
    (assert (identical? [frozen @{:k thawed}] [frozen @{:k thawed}])
            (string kind ": types that agree at every depth are identical"))))

(twins [1 2] @[1 2])
(twins "ab" @"ab")
; A string of 8 bytes or fewer is inline, and a longer one is on the heap.
(twins "abcdefghi" @"abcdefghi")
(twins {:a 1} @{:a 1})
(twins |1 2| @|1 2|)
(twins (bytes 1 2) (@bytes 1 2))
(twins [] @[])
(twins "" @"")

; ── values with no twin ───────────────────────────────────────────────
(assert (identical? (list 1 2) (list 1 2)) "two lists built apart")
(assert (not (identical? (list 1) [1])) "a list is no array")
(def f (fn [x] x))
(assert (identical? f f) "a closure is identical to itself")
(assert (not (identical? f (fn [x] x))) "and to no other closure")

(println "identical: all tests passed")
