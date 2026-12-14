(elle/epoch 22)
; audited: 2026-12-14
; A fused `map` chain — inline, named, cross-unit or numeric — frees no heap
; element or accumulator member it still reads, under --trace=guardfree.
;
; docs/impl/dissolution.md
; docs/impl/dissolution/inline.md
;
; `(map f xs)` / `(map g (map f xs))` over a proven immutable array with inline
; lambdas dissolves to one inlined index-walk loop. The loop mints
; a fresh @array accumulator, fills it with the per-element results, and freezes
; it; the base array (a fresh literal here) is owned by the loop's `coll` binding
; and freed at scope exit. This fixture drives that path with HEAP element values
; — strings and structs — so that any over-free (a base element freed under the
; loop's read, or an accumulator member freed before the result is consumed)
; faults at the exact access under `--trace=guardfree`, rather than leaking
; silently. The plain-VM run also asserts the values, so a miscompile is loud
; either way.
;
; Every string ends in the 10 bytes `-heap-elem`, so it runs over 8 bytes: a
; shorter string lives in its value and has no page to free
; (docs/impl/inline.md).

; Single map producing heap strings; the results are read back after the loop.
(def ss (map (fn [x] (string "n" x "-heap-elem")) [1 2 3]))
(assert (= ss ["n1-heap-elem" "n2-heap-elem" "n3-heap-elem"])
        "single map over heap results")
(assert (= (get ss 2) "n3-heap-elem")
        "fused heap element survives to a later read")

; Single map producing heap structs, then read a field back out.
(def structs (map (fn [x] {:v x :s (string "k" x "-heap-elem")}) [10 20 30]))
(assert (= (get (get structs 1) :v) 20) "fused struct element field read")
(assert (= (get (get structs 1) :s) "k20-heap-elem")
        "fused struct heap field read")

; Composition producing a heap chain — the intermediate string array dissolves,
; and the outer result's heap members must outlive the (gone) intermediate.
(def chained
  (map (fn [s] (string s "!"))
       (map (fn [x] (string "v" x "-heap-elem")) [1 2 3])))
(assert (= chained ["v1-heap-elem!" "v2-heap-elem!" "v3-heap-elem!"])
        "fused composition over heap values")
(assert (= (get chained 0) "v1-heap-elem!")
        "fused composition heap element survives")

; The base array elements are themselves heap values (strings), read through the
; transform — the loop must not free a base element under its own (get coll i).
(def upper
  (map (fn [w] (string/upcase w)) ["ab-heap-elem" "cd-heap-elem" "ef-heap-elem"]))
(assert (= upper ["AB-HEAP-ELEM" "CD-HEAP-ELEM" "EF-HEAP-ELEM"])
        "fused map over a heap-element base array")

; A Var-bound base under heap values: the base array is bound to a Var (a
; heap-element literal), then mapped. The fused loop reads `coll` — the aliased
; base — by index; an over-free of the base under the loop's own read, or of the
; base binding while the accumulator still holds derived heap members, faults here
; under --trace=guardfree. The base Var is also read AFTER the map, so it must
; survive the loop, not be consumed by it.
(def base ["p-heap-elem" "q-heap-elem" "r-heap-elem"])
(def viamap (map (fn [s] (string s "+" s)) base))
(assert (= viamap
           ["p-heap-elem+p-heap-elem" "q-heap-elem+q-heap-elem"
            "r-heap-elem+r-heap-elem"]) "Var-base fused map over heap elements")
(assert (= (get base 1) "q-heap-elem")
        "the base Var survives the fused loop (not consumed)")

; The mutable-array arm: over a @array base the fused loop returns the
; accumulator UNFROZEN.
; Driving it with heap element values, then reading them back and mutating the
; result in place: an over-free of a base element under the loop's own read, or of
; an accumulator member before the result is consumed, faults here under
; --trace=guardfree. The unfrozen result is genuinely mutable, so a later push
; exercises the live @array on the region path.
(def mm (map (fn [x] (string "m" x "-heap-elem")) @[1 2 3]))
(assert (= (mutable? mm) true)
        "mutable-base fused map returns an unfrozen array")
(assert (= (get mm 0) "m1-heap-elem")
        "mutable-base fused map over heap elements")
(assert (= (get mm 2) "m3-heap-elem")
        "mutable-base fused heap element survives to a read")
(push mm (string "m" 4 "-heap-elem"))
(assert (= (get mm 3) "m4-heap-elem")
        "the unfrozen heap result accepts an in-place push")

; Loop the whole thing so repeated fused mints/frees exercise region-id churn:
; a stale accumulator or base region would be reused and fault on a later pass.
(def @acc "")
(def @i 0)
(while (< i 50)
  (let [r (map (fn [x] (string "r" x "-heap-elem")) [1 2 3])]
    (assign acc (get r 0)))
  (assign i (+ i 1)))
(assert (= acc "r1-heap-elem")
        "repeated fused loops stay sound under region-id churn")

; Named same-unit function inlining: a `(map wrap xs)` naming a top-level `defn`
; inlines `wrap`'s body by CLONING it with fresh bindings and HirIds. Drive the
; cloned body with heap element values (strings) read back after the loop — an
; over-free of a base element under the cloned body's read, or of an accumulator
; member before the result is consumed, faults here under --trace=guardfree. The
; definition persists (it is cloned, not moved), so it is also called directly
; afterward.
(defn wrap [s]
  (string "<" s ">"))
(def wrapped (map wrap ["a-heap-elem" "b-heap-elem" "c-heap-elem"]))
(assert (= wrapped ["<a-heap-elem>" "<b-heap-elem>" "<c-heap-elem>"])
        "named-fn inline over heap elements")
(assert (= (get wrapped 2) "<c-heap-elem>")
        "named-fn inlined heap element survives a read")
(assert (= (wrap "z-heap-elem") "<z-heap-elem>")
        "the inlined definition is still callable directly")

; A named 2-arg combinator inlined into a fold over heap accumulators: the fold
; rebuilds a heap string each step, so the displaced prior must survive the read
; that builds its successor.
(defn joinf [acc s]
  (string acc s))
(def joined (fold joinf "" ["p-heap-elem" "q-heap-elem" "r-heap-elem"]))
(assert (= joined "p-heap-elemq-heap-elemr-heap-elem")
        "named-combinator fold over heap accumulators")

; A named LET-body function inlined over heap element values: a fragment closes
; over `let` bindings, so `tag`'s body — a `let` binding a fresh heap string, then
; wrapping it — is grafted inline with the let's own binding re-minted per element.
; Driving it over heap elements under --trace=guardfree faults on any over-free of
; the inner let-bound heap value under the loop's read, or of an accumulator member
; before the result is consumed. The definition persists (cloned, not moved), so it
; is also called directly afterward.
(defn tag [w]
  (let [inner (string "[" w)]
    (string inner "]")))
(def tagged (map tag ["a-heap-elem" "b-heap-elem" "c-heap-elem"]))
(assert (= tagged ["[a-heap-elem]" "[b-heap-elem]" "[c-heap-elem]"])
        "named let-body inline over heap elements")
(assert (= (get tagged 2) "[c-heap-elem]")
        "let-body inlined heap element survives a read")
(assert (= (tag "z-heap-elem") "[z-heap-elem]")
        "the inlined let-body definition is still callable")

; Cross-unit named-function inlining over HEAP element values: `identity` is a
; stdlib `(defn identity [x] x)`, so `(map identity xs)` inlines a body carried
; across the compile-unit boundary. The inlined body threads the base element
; straight into the accumulator — the result member IS the base element (aliased)
; — so an over-free of a base element under the loop's own read, or of the base
; binding while the accumulator still holds its aliased members, faults here under
; --trace=guardfree. The base is also read after the loop, so it must survive (not
; be consumed by the fused loop).
(def idbase ["h-heap-elem" "i-heap-elem" "j-heap-elem"])
(def idmapped (map identity idbase))
(assert (= idmapped ["h-heap-elem" "i-heap-elem" "j-heap-elem"])
        "cross-unit stdlib-fn inline over heap elements")
(assert (= (get idmapped 2) "j-heap-elem")
        "cross-unit inlined heap element survives a read")
(assert (= (get idbase 0) "h-heap-elem")
        "the base survives the cross-unit fused loop")

; A `(numeric!)`-declared raw-`%`-intrinsic kernel splices an OPCODE into the loop
; body in place of a call, so the accumulator's mint/fill/freeze is the loop's
; whole region surface. The result then feeds a heap-producing map, so a stale
; accumulator region — freed before its members are consumed — faults at that read
; under --trace=guardfree. Looped so repeated fused mints/frees churn region ids.
(defn scale [x]
  (numeric!)
  (%mul x 3))

(def scaled (map scale [1 2 3]))
(assert (= scaled [3 6 9]) "numeric kernel inlines to the right value")
(def labels (map (fn [n] (string "s" n "-heap-elem")) scaled))
(assert (= (get labels 2) "s9-heap-elem")
        "the fused kernel's result feeds a heap map")

(def @klast 0)
(def @k 0)
(while (< k 50)
  (assign klast (get (map scale [1 2 3]) 2))
  (assign k (+ k 1)))
(assert (= klast 9) "repeated fused numeric kernels stay sound under id churn")

(println "region-map-fuse-uaf: ok")
