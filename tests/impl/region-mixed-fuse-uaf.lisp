(elle/epoch 22)
; audited: 2026-12-14
; A fused mixed map/filter chain frees no heap element its guard or transform
; reads, under --trace=guardfree.
;
; docs/impl/dissolution/stages.md
;
; A mixed `(map f (filter p xs))` / `(filter q (map g xs))` over a proven immutable
; array with inline non-capturing lambdas (a composition declines a capture) fuses
; to ONE index-walk loop: a `map`
; stage transforms the threaded element, a `filter` stage binds it once and pushes
; under a guard, and the intermediate array between the two ops never exists. This
; fixture drives that path with HEAP element values — strings and structs — so that
; any over-free (a base element freed under the loop's read in a transform or a
; guard, or an accumulator member freed before the frozen result is consumed) faults
; at the exact access under --trace=guardfree, rather than leaking silently. The
; plain-VM run also asserts the values, so a miscompile is loud either way. The
; lambdas are reorder-safe (`string?`/`integer?` type tests, `string`/`length`
; transforms), so the composition fuses into one loop rather than the inner-only
; fallback.
;
; Every string ends in the 10 bytes `-heap-elem`, so it runs over 8 bytes: a
; shorter string lives in its value and has no page to free
; (docs/impl/inline.md).

; map-of-filter over heap strings: keep the strings (guard reads each heap element),
; then transform the survivors into fresh heap strings pushed into the accumulator.
; A dropped element (the integer) must not free a kept heap string, and vice-versa.
(def kept
  (map (fn [s] (string s "!"))
       (filter (fn [s] (string? s))
               ["a-heap-elem" 1 "bb-heap-elem" 2 "ccc-heap-elem"])))
(assert (= kept ["a-heap-elem!" "bb-heap-elem!" "ccc-heap-elem!"])
        "mixed map-of-filter over heap strings")
(assert (= (get kept 2) "ccc-heap-elem!")
        "fused mixed heap survivor survives a later read")

; filter-of-map: transform each element into a fresh heap string FIRST, then guard
; the transformed value. The guard reads the mapped heap value; the accumulator
; holds the mapped heap strings, which must outlive the (gone) intermediate array.
(def mapped
  (filter (fn [s] (string? s))
          (map (fn [x] (string "n" x "-heap-elem")) [1 2 3])))
(assert (= mapped ["n1-heap-elem" "n2-heap-elem" "n3-heap-elem"])
        "mixed filter-of-map producing heap values")
(assert (= (get mapped 0) "n1-heap-elem")
        "fused mixed mapped heap element survives")

; Mixed over heap structs: filter by a heap field's type, then read a field of the
; survivor back out through the map. The guard and the transform both dereference
; the heap struct; a dropped struct must not free a kept one.
(def structs
  (map (fn [r] (get r :s))
       (filter (fn [r] (string? (get r :s)))
               [{:v 1 :s "x-heap-elem"} {:v 2 :s "y-heap-elem"}
                {:v 3 :s "z-heap-elem"}])))
(assert (= structs ["x-heap-elem" "y-heap-elem" "z-heap-elem"])
        "mixed over heap structs, field read back out")
(assert (= (get structs 1) "y-heap-elem")
        "fused mixed struct heap field survives")

; The base array is bound to a Var (heap-element literal, mixed types) and read
; AFTER the mixed loop, so the fused loop must not consume/free the base — it reads
; `coll` by index and the base outlives the loop. The `string?` guard drops the
; integers; the survivors are transformed into fresh heap strings.
(def base ["p-heap-elem" 0 "qq-heap-elem" 0 "rrr-heap-elem"])
(def viamix (map (fn [s] (string s s)) (filter (fn [s] (string? s)) base)))
(assert (= viamix
           ["p-heap-elemp-heap-elem" "qq-heap-elemqq-heap-elem"
            "rrr-heap-elemrrr-heap-elem"])
        "Var-base mixed fused loop over heap elements")
(assert (= (get base 0) "p-heap-elem")
        "the base Var survives the fused loop (not consumed)")

; Loop the whole thing so repeated fused mints/frees exercise region-id churn: a
; stale accumulator or base region would be reused and fault on a later pass.
(def @acc "")
(def @i 0)
(while (< i 50)
  (let [r (map (fn [s] (string s "z"))
               (filter (fn [s] (string? s)) ["keep-heap-elem" 7 "q-heap-elem"]))]
    (assign acc (get r 0)))
  (assign i (+ i 1)))
(assert (= acc "keep-heap-elemz")
        "repeated fused mixed loops stay sound under region-id churn")

(println "region-mixed-fuse-uaf: ok")
