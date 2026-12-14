(elle/epoch 22)
; audited: 2026-12-14
; A fused `map-indexed` frees no heap element its position binding wraps or its
; accumulator keeps, under --trace=guardfree.
;
; docs/impl/dissolution/stages.md
;
; `(map-indexed f xs)` dissolves to an index-walk loop whose element statement binds
; the walk's induction variable to the function's first parameter and the element to
; its second. Two things put heap values on a path no other stage takes. The stage
; binds TWO locals per element where every other stage binds one, so the element's
; region must survive the position binding that wraps it. And over an immutable
; base the result is a frozen copy of the accumulator, so its heap elements must
; outlive the accumulator's own release — including where the function hands the
; BASE's own element straight through, which puts a base-owned heap value into a
; result that outlives the loop. This fixture drives all of it with heap values in
; every role, so an over-free faults at the exact access under --trace=guardfree
; rather than leaking silently. The plain-VM run also asserts the values, so a
; miscompile is loud either way.
;
; Every string ends in the 10 bytes `-heap-elem`, so it runs over 8 bytes: a
; shorter string lives in its value and has no page to free
; (docs/impl/inline.md).
;
; The composition cases use single-primitive bodies (`string`, `string?`): a
; variadic comparison like `>` routes through `apply` and is not reorder-safe, so
; it would decline the composition and gauge nothing.

; The function mints a fresh heap string per element from BOTH parameters, so the
; position and the element are live in one body and the result outlives the loop.
(def tagged
  (map-indexed (fn [i s] (string i ":" s))
               ["aa-heap-elem" "bb-heap-elem" "cc-heap-elem"]))
(assert (= (->list tagged)
           (list "0:aa-heap-elem" "1:bb-heap-elem" "2:cc-heap-elem"))
        "map-indexed over heap strings reads the position beside the element")
(assert (= (get tagged 2) "2:cc-heap-elem")
        "the accumulator's fresh heap elements outlive the loop that filled them")

; The function hands the BASE's own element through under a position test, so a
; base-owned heap value enters the accumulator: the base must still own it after the
; loop, and the accumulator must not free it.
(def picked
  (map-indexed (fn [i s] (if (even? i) s "-"))
               ["pp-heap-elem" "qq-heap-elem" "rr-heap-elem"]))
(assert (= (->list picked) (list "pp-heap-elem" "-" "rr-heap-elem"))
        "a base element handed straight out under its position")
(assert (= (get picked 0) "pp-heap-elem")
        "the accumulator's borrowed element stays live")

; Heap struct elements: the function dereferences a heap field per element and pairs
; it with the position, so both a read out of arg0 and a fresh aggregate ride one
; element statement.
(def rich
  (map-indexed (fn [i r] {:at i :v (get r :v)})
               [{:v "x-heap-elem"} {:v "yy-heap-elem"}]))
(assert (= (get (get rich 1) :v) "yy-heap-elem")
        "a heap field read per element survives the position binding")
(assert (= (get (get rich 1) :at) 1) "and the position is the walk's own index")

; The result is a frozen copy of the accumulator, so its heap elements must outlive
; the accumulator the loop filled. A push copies the result into a new array.
(assert (= (type-of picked) :array)
        "the result over an immutable base is frozen")
(def grown (push picked "zz-heap-elem"))
(assert (= (->list grown)
           (list "pp-heap-elem" "-" "rr-heap-elem" "zz-heap-elem"))
        "a push copies the frozen result and its heap elements")
(assert (= (->list picked) (list "pp-heap-elem" "-" "rr-heap-elem"))
        "the frozen result keeps its heap elements")

; map-over-map-indexed: no intermediate array, so the indexed transform's fresh heap
; string is reachable only through the loop's own local until the outer transform
; consumes it.
(def mapped
  (map (fn [s] (string "v" s))
       (map-indexed (fn [i s] (string i s))
                    ["a-heap-elem" "bb-heap-elem" "c-heap-elem"])))
(assert (= (->list mapped)
           (list "v0a-heap-elem" "v1bb-heap-elem" "v2c-heap-elem"))
        "map over a map-indexed, no intermediate array")

; map-indexed over a MAP prefix: the prefix mints a fresh heap string per element and
; the indexed stage consumes it under the base's own numbering, which the prefix
; preserves.
(def staged
  (map-indexed (fn [i s] (string i s))
               (map (fn [x] (string "o" x "-heap-elem")) [7 8 9])))
(assert (= (->list staged)
           (list "0o7-heap-elem" "1o8-heap-elem" "2o9-heap-elem"))
        "map-indexed over a map prefix numbers by the base walk")

; A shortening op OUTER to a map-indexed fuses whole and drops elements the indexed
; stage already minted: those must free while the survivors stay in the accumulator.
; The indexed stage mints a fresh array to drop and a fresh string to keep.
(def kept
  (filter (fn [s] (string? s))
          (map-indexed (fn [i s] (if (even? i) [s] (string i s)))
                       ["a-heap-elem" "b-heap-elem" "c-heap-elem" "d-heap-elem"])))
(assert (= (->list kept) (list "1b-heap-elem" "3d-heap-elem"))
        "a filter outer to a map-indexed keeps the fresh strings")
(def run
  (take-while (fn [s] (string? s))
              (map-indexed (fn [i s] (if (< i 2) (string i s) 3))
                           ["a-heap-elem" "b-heap-elem" "c-heap-elem"])))
(assert (= (->list run) (list "0a-heap-elem" "1b-heap-elem"))
        "a take-while outer to a map-indexed ends the run on a minted value")

; A scalar terminal over a map-indexed: the transformed values reach the terminal's
; guard with no array between them, so each is freed as the walk moves on.
(def tallied
  (count (fn [s] (string? s))
         (map-indexed (fn [i r] (if (even? i) (get r :v) i))
                      [{:v "a-heap-elem"} {:v "b-heap-elem"}])))
(assert (= tallied 1)
        "a scalar terminal over a map-indexed reads each transform")

; An EMPTY base freezes the accumulator the loop allocated and never filled, and
; the base still frees normally.
(def empty-run (map-indexed (fn [i s] (string i s)) []))
(assert (= (type-of empty-run) :array) "an empty base gives an empty array")

; The base array is bound to a Var and read AFTER the walk, so the fused loop must
; not consume or free the base — it reads `coll` by index and the base outlives it.
(def base ["p-heap-elem" "qq-heap-elem" "rrr-heap-elem"])
(def viaindex (map-indexed (fn [i s] (string i s)) base))
(assert (= (length viaindex) 3) "Var-base map-indexed over heap elements")
(assert (= (get base 0) "p-heap-elem")
        "the base Var survives the fused walk (not consumed)")

; A renumbering stage INNER to a map-indexed declines the chain, so the stdlib op
; runs over heap elements and the base stays readable.
(def declined
  (map-indexed (fn [i s] (string i s))
               (filter (fn [x] (string? x)) ["a-heap-elem" 2 "c-heap-elem"])))
(assert (= (->list declined) (list "0a-heap-elem" "1c-heap-elem"))
        "a filter inner to a map-indexed declines to the stdlib op")

; The mutable-base decline runs the stdlib op over heap elements too, and the base
; stays readable afterwards.
(def @mbase @["a-heap-elem" "bb-heap-elem" "ccc-heap-elem"])
(assert (= (length (map-indexed (fn [i s] (string i s)) mbase)) 3)
        "mutable-base map-indexed declines to the stdlib op")
(assert (= (get mbase 1) "bb-heap-elem")
        "the mutable base survives the declined walk")
(def mtagged (map-indexed (fn [i s] (string i s)) mbase))
(push mtagged "zz-heap-elem")
(assert (= (->list mtagged)
           (list "0a-heap-elem" "1bb-heap-elem" "2ccc-heap-elem" "zz-heap-elem"))
        "a mutable base gives a mutable result that keeps its heap elements")

; Loop the whole thing so repeated fused mints/frees exercise region-id churn: a
; stale element or accumulator region would be reused and fault on a later pass.
(def @acc 0)
(def @i 0)
(while (< i 50)
  (let [r (map (fn [s] (string "v" s))
               (map-indexed (fn [j s] (string j s))
                            ["a-heap-elem" "bb-heap-elem" "c-heap-elem"]))]
    (assign acc (+ acc (length r))))
  (assign i (+ i 1)))
(assert (= acc 150) "repeated fused walks stay sound under region-id churn")

(println "region-map-indexed-fuse-uaf: ok")
