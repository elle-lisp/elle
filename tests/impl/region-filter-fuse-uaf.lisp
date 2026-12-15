(elle/epoch 22)
; audited: 2026-12-14
; A fused `filter` frees no heap element its guard reads or its accumulator
; keeps, under --trace=guardfree.
;
; docs/impl/dissolution/stages.md
;
; `(filter p xs)` over a proven immutable array with an inline
; predicate dissolves to an index-walk loop with a GUARDED push: it binds the
; element once, tests the predicate, and pushes the element into a fresh @array
; only when the predicate passes, then freezes it. This fixture drives that path
; with HEAP element values — strings and structs — so that any over-free (a base
; element freed under the loop's read of it in the predicate or the push, or an
; accumulator member freed before the result is consumed) faults at the exact
; access under --trace=guardfree, rather than leaking silently. The plain-VM run
; also asserts the values, so a miscompile is loud either way.
;
; Every string ends in the 10 bytes `-heap-elem`, so it runs over 8 bytes: a
; shorter string lives in its value and has no page to free
; (docs/impl/inline.md). Each length a predicate tests counts them.

; Single filter that KEEPS heap strings, read back after the loop. The predicate
; reads the heap element (its length); the survivors are the heap strings pushed
; into the accumulator.
(def kept
  (filter (fn [s] (> (length s) 11))
          ["a-heap-elem" "bb-heap-elem" "ccc-heap-elem" "d-heap-elem"]))
(assert (= kept ["bb-heap-elem" "ccc-heap-elem"])
        "single filter over heap strings")
(assert (= (get kept 1) "ccc-heap-elem")
        "fused heap survivor survives to a later read")

; Filter over heap structs, keeping by a field, then read a field back out. The
; predicate dereferences the heap element; a dropped struct must not free one that
; is kept, and vice-versa.
(def structs
  (filter (fn [r] (> (get r :v) 15))
          [{:v 10 :s "a-heap-elem"} {:v 20 :s "b-heap-elem"}
           {:v 30 :s "c-heap-elem"}]))
(assert (= (length structs) 2) "two structs kept")
(assert (= (get (get structs 0) :v) 20) "kept struct field read")
(assert (= (get (get structs 1) :s) "c-heap-elem") "kept struct heap field read")

; The base array is bound to a Var (heap-element literal) and read AFTER the
; filter, so the fused loop must not consume/free the base — it reads `coll` by
; index and the base outlives the loop.
(def base ["p-heap-elem" "qq-heap-elem" "rrr-heap-elem"])
(def viafilter (filter (fn [s] (> (length s) 11)) base))
(assert (= viafilter ["qq-heap-elem" "rrr-heap-elem"])
        "Var-base fused filter over heap elements")
(assert (= (get base 0) "p-heap-elem")
        "the base Var survives the fused loop (not consumed)")

; A filter-of-filter over heap strings: the element is pushed through TWO nested
; guards. Both predicates are reorder-safe type tests, so the composition fuses;
; the point here is the guarded push of a HEAP value through nested `if`s.
(def nested
  (filter (fn [x] (string? x))
          (filter (fn [x] (string? x))
                  ["v1-heap-elem" "v2-heap-elem" "v3-heap-elem"])))
(assert (= nested ["v1-heap-elem" "v2-heap-elem" "v3-heap-elem"])
        "filter-of-filter over heap values")
(assert (= (get nested 0) "v1-heap-elem") "nested-guard heap survivor survives")

; A filter OUTER to a mapcat runs inside the mapcat's inner walk and drops spliced
; elements the fan-out already minted: those must free while the survivors stay in
; the accumulator. The fan-out mints a fresh array to drop and a fresh string to
; keep.
(def fanned
  (filter (fn [s] (string? s))
          (mapcat (fn [s] [[s] (string s s)]) ["a-heap-elem" "b-heap-elem"])))
(assert (= (->list fanned)
           (list "a-heap-elema-heap-elem" "b-heap-elemb-heap-elem"))
        "a filter outer to a mapcat keeps the fresh strings")

; A filter INNER to a mapcat fuses: the guard drops a base element before the
; fan-out runs, and the survivors' heap strings reach the accumulator twice each.
(def inner-filtered
  (mapcat (fn [s] [s s])
          (filter (fn [x] (string? x)) ["a-heap-elem" 2 "c-heap-elem"])))
(assert (= (->list inner-filtered)
           (list "a-heap-elem" "a-heap-elem" "c-heap-elem" "c-heap-elem"))
        "a filter inner to a mapcat fuses over heap elements")

; The mutable-array arm: over a @array base the fused guarded-push loop returns
; the survivor accumulator UNFROZEN (docs/impl/dissolution.md). Driving it with
; heap element values, then mutating the result: an over-free of a base element
; under the predicate/push read, or of a survivor member before the result is
; consumed, faults here under --trace=guardfree.
(def mf
  (filter (fn [s] (> (length s) 11))
          @["a-heap-elem" "bb-heap-elem" "ccc-heap-elem" "d-heap-elem"]))
(assert (= (mutable? mf) true)
        "mutable-base fused filter returns an unfrozen array")
(assert (= (get mf 0) "bb-heap-elem") "mutable-base fused filter heap survivor")
(assert (= (get mf 1) "ccc-heap-elem")
        "mutable-base fused filter second heap survivor")
(push mf "ee-heap-elem")
(assert (= (get mf 2) "ee-heap-elem")
        "the unfrozen survivor array accepts an in-place push")

; Loop the whole thing so repeated fused mints/frees exercise region-id churn: a
; stale accumulator or base region would be reused and fault on a later pass.
(def @acc "")
(def @i 0)
(while (< i 50)
  (let [r (filter (fn [s] (> (length s) 11))
                  ["z-heap-elem" "keep-heap-elem" "q-heap-elem"])]
    (assign acc (get r 0)))
  (assign i (+ i 1)))
(assert (= acc "keep-heap-elem")
        "repeated fused filter loops stay sound under region-id churn")

(println "region-filter-fuse-uaf: ok")
