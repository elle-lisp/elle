(elle/epoch 22)
; audited: 2026-12-14
; A fused `mapcat` frees no heap value its accumulator keeps out of a dead
; per-element array, under --trace=guardfree.
;
; docs/impl/dissolution/stages.md
;
; `(mapcat f xs)` dissolves to an index-walk loop whose element statement binds the
; collection `f` returns and walks it with a SECOND `while`, splicing the rest of the
; pipeline inside that inner walk. Three roles put heap values on a path no other
; stage takes. The per-element collection is a fresh region born and abandoned once
; per base element, while the accumulator keeps values read out of it — so those must
; outlive the collection that carried them. The function may hand the BASE's own
; element through that collection, which routes a base-owned heap value into an
; accumulator that outlives the loop. And over an immutable base the result is a
; frozen copy of that accumulator, so its heap elements must outlive the
; accumulator's own release, while over a mutable base the caller holds the very
; object the loop filled. This fixture drives all of it with heap values in every
; role, so an over-free faults at the exact access under --trace=guardfree rather
; than leaking silently. The plain-VM run also asserts the values, so a miscompile
; is loud either way.
;
; Every string ends in the 10 bytes `-heap-elem`, so it runs over 8 bytes: a
; shorter string lives in its value and has no page to free
; (docs/impl/inline.md).
;
; The composition cases use single-primitive bodies (`string`, `string?`,
; `length`): a variadic comparison like `>` routes through `apply` and is not
; reorder-safe, so it would decline the composition and gauge nothing.

; The function mints a fresh heap array holding two fresh heap strings per base
; element. That array dies as the walk moves on; what the accumulator keeps must not.
(def spread
  (mapcat (fn [s] [(string s "!") (string s "?")])
          ["aa-heap-elem" "bb-heap-elem" "cc-heap-elem"]))
(assert (= (->list spread)
           (list "aa-heap-elem!" "aa-heap-elem?" "bb-heap-elem!" "bb-heap-elem?"
                 "cc-heap-elem!" "cc-heap-elem?"))
        "each base element's fresh run reaches the accumulator")
(assert (= (get spread 5) "cc-heap-elem?")
        "the accumulator's heap elements outlive the per-element array that held them")

; The function hands the BASE's own element through the per-element array, so a
; base-owned heap value enters the accumulator: the base must still own it after the
; loop, and neither the accumulator nor the dead per-element array may free it.
(def echoed (mapcat (fn [s] [s s]) ["pp-heap-elem" "qq-heap-elem"]))
(assert (= (->list echoed)
           (list "pp-heap-elem" "pp-heap-elem" "qq-heap-elem" "qq-heap-elem"))
        "a base element handed through the per-element array, twice")
(assert (= (get echoed 0) "pp-heap-elem")
        "the accumulator's borrowed element stays live")

; Heap struct elements: the function dereferences a heap field per element and pairs
; it with a fresh aggregate, so a read out of arg0 and a fresh struct ride one
; per-element array.
(def rich
  (mapcat (fn [r] [(get r :v) {:v (get r :v)}])
          [{:v "x-heap-elem"} {:v "yy-heap-elem"}]))
(assert (= (get rich 2) "yy-heap-elem")
        "a heap field read per element survives the inner walk")
(assert (= (get (get rich 3) :v) "yy-heap-elem")
        "and so does a fresh aggregate beside it")

; An EMPTY per-element result contributes nothing and still frees: the inner walk
; runs zero times while the base element's own region is read and released as usual.
; `->array` is a proven array producer, so this fuses, and its result's LENGTH varies
; per element — including to zero.
(def sparse
  (mapcat (fn [s] (->array s)) [[] ["kk-heap-elem" "kk-heap-elem"] []]))
(assert (= (->list sparse) (list "kk-heap-elem" "kk-heap-elem"))
        "an empty per-element result enters nothing into the accumulator")

; The result is a frozen copy of the accumulator, so its heap elements must outlive
; the accumulator the loop filled. A push copies the result into a new array.
(assert (= (type-of echoed) :array)
        "the result over an immutable base is frozen")
(def grown (push echoed "zz-heap-elem"))
(assert (= (->list grown)
           (list "pp-heap-elem" "pp-heap-elem" "qq-heap-elem" "qq-heap-elem"
                 "zz-heap-elem"))
        "a push copies the frozen result and its heap elements")
(assert (= (->list echoed)
           (list "pp-heap-elem" "pp-heap-elem" "qq-heap-elem" "qq-heap-elem"))
        "the frozen result keeps its heap elements")

; map-over-mapcat: no flat collection between the ops, so each spliced element is
; reachable only through the inner walk's own local until the outer transform
; consumes it.
(def mapped
  (map (fn [s] (string "v" s))
       (mapcat (fn [s] [s (string s s)]) ["a-heap-elem" "bb-heap-elem"])))
(assert (= (->list mapped)
           (list "va-heap-elem" "va-heap-elema-heap-elem" "vbb-heap-elem"
                 "vbb-heap-elembb-heap-elem"))
        "map over a mapcat, no flat collection")

; mapcat over a MAP prefix: the prefix mints a fresh heap string per element and the
; fan-out splices it into a fresh array, so a value born in one stage dies in another.
(def staged
  (mapcat (fn [s] [s s]) (map (fn [x] (string "o" x "-heap-elem")) [7 8])))
(assert (= (->list staged)
           (list "o7-heap-elem" "o7-heap-elem" "o8-heap-elem" "o8-heap-elem"))
        "mapcat over a map prefix fans out the transformed values")

; A filter OUTER to a mapcat runs inside the inner walk and drops spliced elements
; the fan-out already minted: those must free while the survivors stay in the
; accumulator. The fan-out mints a fresh array to drop and a fresh string to keep.
(def kept
  (filter (fn [s] (string? s))
          (mapcat (fn [s] [[s] (string s s)]) ["a-heap-elem" "b-heap-elem"])))
(assert (= (->list kept)
           (list "a-heap-elema-heap-elem" "b-heap-elemb-heap-elem"))
        "a filter outer to a mapcat keeps the fresh strings")

; A scalar terminal over a mapcat: each spliced element reaches the terminal's guard
; with no array between them, so each is freed as the inner walk moves on.
(def tallied
  (count (fn [s] (string? s))
         (mapcat (fn [r] [(get r :v) 3]) [{:v "a-heap-elem"} {:v "b-heap-elem"}])))
(assert (= tallied 2)
        "a scalar terminal over a mapcat reads each spliced element")

; A search over a mapcat hands a spliced heap element back out of the loop, so the
; answer must survive the per-element array it was read from.
(def found
  (find (fn [s] (string? s))
        (mapcat (fn [s] [(length s) (string s s)]) ["a-heap-elem" "b-heap-elem"])))
(assert (= found "a-heap-elema-heap-elem")
        "a search over a mapcat hands a spliced element out")

; An EMPTY base freezes the accumulator the loop allocated and never filled, and
; the base still frees normally.
(def empty-run (mapcat (fn [s] [s s]) []))
(assert (= (type-of empty-run) :array) "an empty base gives an empty array")

; The base array is bound to a Var and read AFTER the walk, so the fused loop must
; not consume or free the base — it reads `coll` by index and the base outlives it.
(def base ["p-heap-elem" "qq-heap-elem" "rrr-heap-elem"])
(def viabase (mapcat (fn [s] [s]) base))
(assert (= (length viabase) 3) "Var-base mapcat over heap elements")
(assert (= (get base 0) "p-heap-elem")
        "the base Var survives the fused walk (not consumed)")

; A list-returning function is unproven for the indexed inner walk, so the chain
; declines — the stdlib op runs over heap elements and the base stays readable.
(def declined (mapcat (fn [s] (list s s)) ["a-heap-elem" "bb-heap-elem"]))
(assert (= (->list declined)
           (list "a-heap-elem" "a-heap-elem" "bb-heap-elem" "bb-heap-elem"))
        "a list-returning function declines to the stdlib op")

; A filter INNER to a mapcat fuses: the guard drops a base element before the
; fan-out runs, and the survivors' heap strings reach the accumulator twice each.
(def inner-filtered
  (mapcat (fn [s] [s s])
          (filter (fn [x] (string? x)) ["a-heap-elem" 2 "c-heap-elem"])))
(assert (= (->list inner-filtered)
           (list "a-heap-elem" "a-heap-elem" "c-heap-elem" "c-heap-elem"))
        "a filter inner to a mapcat fuses over heap elements")

; A take-while OUTER to a mapcat gates its stage inside the fan-out's walk, so the
; per-element arrays are still minted and freed after the run ends.
(def outer-run
  (take-while (fn [s] (string? s))
              (mapcat (fn [s] [s (string s s) 3]) ["a-heap-elem" "b-heap-elem"])))
(assert (= (->list outer-run) (list "a-heap-elem" "a-heap-elema-heap-elem"))
        "a take-while outer to a mapcat keeps the leading run of heap strings")

; The mutable-base arm fuses a lone mapcat, and the base stays readable afterwards.
; The result is the accumulator UNFROZEN, so the caller may mutate in place — the
; object the loop filled is the object handed out, holding heap elements.
(def @mbase @["a-heap-elem" "bb-heap-elem"])
(def mres (mapcat (fn [s] [s (string s s)]) mbase))
(assert (= (->list mres)
           (list "a-heap-elem" "a-heap-elema-heap-elem" "bb-heap-elem"
                 "bb-heap-elembb-heap-elem"))
        "a lone mapcat fuses over a mutable @array base of heap elements")
(assert (= (get mbase 1) "bb-heap-elem")
        "the mutable base survives the fused walk")
(push mres "zz-heap-elem")
(assert (= (->list mres)
           (list "a-heap-elem" "a-heap-elema-heap-elem" "bb-heap-elem"
                 "bb-heap-elembb-heap-elem" "zz-heap-elem"))
        "the unfrozen result is mutable in place and keeps its heap elements")

; Loop the whole thing so repeated fused mints/frees exercise region-id churn: a
; stale per-element array, element or accumulator region would be reused and fault on
; a later pass.
(def @acc 0)
(def @i 0)
(while (< i 50)
  (let [r (map (fn [s] (string "v" s))
               (mapcat (fn [s] [s (string s s)]) ["a-heap-elem" "bb-heap-elem"]))]
    (assign acc (+ acc (length r))))
  (assign i (+ i 1)))
(assert (= acc 200) "repeated fused walks stay sound under region-id churn")

(println "region-mapcat-fuse-uaf: ok")
