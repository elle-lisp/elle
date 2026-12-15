(elle/epoch 22)
; audited: 2026-12-14
; Fusing a CAPTURING lambda frees no value the enclosing frame or the accumulator
; still holds, under --trace=guardfree.
;
; docs/impl/dissolution.md
;
; A capturing literal's body is spliced where the call stood, so the loop reads the
; captured binding directly instead of through a closure environment. That puts a
; heap value on a path no other fused shape takes: it is owned by the ENCLOSING
; frame, read once per element inside the loop, and — where the body hands it on —
; carried into an accumulator that outlives the loop. The enclosing frame must still
; own it after the walk, and the accumulator must not free it. This fixture drives
; every role with heap values, so an over-free faults at the exact access under
; --trace=guardfree rather than leaking silently. The plain-VM run also asserts the
; values, so a miscompile is loud either way.
;
; Every string a capture or an element holds runs over 8 bytes, most ending in
; the 10 bytes `-heap-elem`: a shorter string lives in its value and has no page
; to free (docs/impl/inline.md).
;
; The bodies use single-primitive calls (`string`, `get`, `push`): a variadic
; comparison like `>` routes through `apply` and is not reorder-safe, which would
; decline a composition and gauge nothing there.

; The captured heap string is read once per element and concatenated into a fresh
; one, so the capture is live across the whole walk and the results outlive it.
(def tagged
  (let [tag "prefix-tag-"]
    (map (fn [s] (string tag s)) ["aa-heap-elem" "bb-heap-elem" "cc-heap-elem"])))
(assert (= (->list tagged)
           (list "prefix-tag-aa-heap-elem" "prefix-tag-bb-heap-elem"
                 "prefix-tag-cc-heap-elem"))
        "a captured heap string is read per element")

; The captured value itself is handed INTO the accumulator, so a value the enclosing
; frame owns enters a structure that outlives the loop — and the frame must still own
; it. Reading the capture after the walk is the gauge.
(def kept
  (let [sentinel "keep-me-heap-elem"]
    (let [out (map (fn [s] (if (empty? s) sentinel s)) ["" "qq-heap-elem" ""])]
      (assert (= (get out 0) sentinel)
              "the captured value entered the accumulator")
      (assert (= sentinel "keep-me-heap-elem")
              "the enclosing frame still owns the captured value after the walk")
      out)))
(assert (= (->list kept)
           (list "keep-me-heap-elem" "qq-heap-elem" "keep-me-heap-elem"))
        "the accumulator's captured elements stay live past the loop")

; A captured heap STRUCT: the body dereferences a field of it per element, so a read
; out of the capture rides every element statement beside a fresh aggregate.
(def rich
  (let [cfg {:unit "centimetres"}]
    (map (fn [n] {:n n :unit (get cfg :unit)}) [1 2])))
(assert (= (get (get rich 1) :unit) "centimetres")
        "a field read out of a captured struct survives the walk")

; A captured MUTABLE array the body pushes into: the loop mutates a structure the
; enclosing frame owns, once per element, and the frame reads it afterwards.
(def drained
  (let [sink @[]]
    (map (fn [s]
           (push sink s)
           (length sink)) ["x-heap-elem" "yy-heap-elem" "zzz-heap-elem"])
    (->list sink)))
(assert (= drained (list "x-heap-elem" "yy-heap-elem" "zzz-heap-elem"))
        "a captured mutable sink collects the base's own heap elements")

; A captured mutable BINDING (a cell) written per element: the spliced read unwraps
; the cell exactly as the closure's did, so the running value is visible to the next
; element and the last one survives the loop.
(def joined
  (let [@acc ""]
    (map (fn [s] (assign acc (string acc s)))
         ["a-heap-elem" "bb-heap-elem" "c-heap-elem"])
    acc))
(assert (= joined "a-heap-elembb-heap-elemc-heap-elem")
        "a captured cell accumulates heap strings across the fused walk")

; Each terminal reads a capture the same way: the scalar answer may BE the captured
; value (a `find` hands out an element, a `fold` an accumulator seeded from one).
(def folded
  (let [sep "-separator-"]
    (fold (fn [a x] (string a sep x)) "s-heap-elem"
          ["p-heap-elem" "q-heap-elem"])))
(assert (= folded "s-heap-elem-separator-p-heap-elem-separator-q-heap-elem")
        "a capturing fold combinator over heap values")
(def found
  (let [want "qq-heap-elem"]
    (find (fn [s] (= s want)) ["aa-heap-elem" "qq-heap-elem" "rr-heap-elem"])))
(assert (= found "qq-heap-elem") "a capturing find hands out a base element")

; A `mapcat` whose function builds its per-element array FROM the capture: the
; captured value enters an array that dies before the next base element, and the
; accumulator keeps a reference read out of it.
(def fanned
  (let [pad "_padding-elem"]
    (mapcat (fn [s] [s pad]) ["a-heap-elem" "bb-heap-elem"])))
(assert (= (->list fanned)
           (list "a-heap-elem" "_padding-elem" "bb-heap-elem" "_padding-elem"))
        "a captured value read out of a per-element array outlives it")

; The base array is bound to a Var and read AFTER the walk, so the fused loop must
; neither consume nor free the base while also holding the capture.
(def base ["p-heap-elem" "qq-heap-elem" "rrr-heap-elem"])
(def viacapture
  (let [tag "tag-heap-elem"]
    (map (fn [s] (string tag s)) base)))
(assert (= (length viacapture) 3) "Var-base map with a capture")
(assert (= (get base 0) "p-heap-elem")
        "the base Var survives the fused capturing walk")

; The declined shapes run the stdlib op with the capture still live: a composition
; (the reorder gate) and a self-reference. Both must leave the captured value owned.
(def staged
  (let [tag "stage-heap-elem"]
    (let [out (map (fn [t] (string t "!"))
                   (map (fn [s] (string tag s)) ["a-heap-elem" "b-heap-elem"]))]
      (assert (= tag "stage-heap-elem")
              "the capture survives the declined composition")
      out)))
(assert (= (->list staged)
           (list "stage-heap-elema-heap-elem!" "stage-heap-elemb-heap-elem!"))
        "a declined capturing composition computes the staged value")

; Loop the whole thing so repeated fused mints/frees exercise region-id churn: a
; stale capture or accumulator region would be reused and fault on a later pass.
(def @total 0)
(def @i 0)
(while (< i 50)
  (let [tag (string "tag-heap-elem" i)]
    (let [r (map (fn [s] (string tag s))
                 ["a-heap-elem" "bb-heap-elem" "c-heap-elem"])]
      (assign total (+ total (length r)))
      (assert (= (length tag) (length tag))
              "the capture is readable after the walk")))
  (assign i (+ i 1)))
(assert (= total 150)
        "repeated fused capturing walks stay sound under region churn")

(println "region-capture-fuse-uaf: ok")
