(elle/epoch 22)
; audited: 2026-12-14
; A fused search frees no heap element its guard reads, and a fused `find`
; frees no answer it hands out of the loop, under --trace=guardfree.
;
; docs/impl/dissolution/terminals.md
;
; `any?`, `all?`, `find` and `find-index` each dissolve to an index-walk loop whose
; last stage is the predicate's guard and whose base case writes a scalar answer and
; clears the `more` sentinel that stops the search. Two roles put heap values on
; that path. The base's heap elements must stay live for the guard that reads them,
; on the deciding iteration and on every earlier one. And `find`'s accumulator
; records a base element — or, over a `map` prefix, the transform's result — and
; hands it out of the loop, past the base binding's own demise, so the result must
; outlive the walk that found it. This fixture drives both with heap values, so an
; over-free faults at the exact access under --trace=guardfree rather than leaking
; silently. The plain-VM run also asserts the values, so a miscompile is loud
; either way.
;
; Every string element ends in the 10 bytes `-heap-elem`, so it runs over 8
; bytes: a shorter string lives in its value and has no page to free
; (docs/impl/inline.md). Each length a predicate tests counts those 10 bytes.
;
; A lone search carries no reorder gate, so its predicate is free to be variadic
; (`>` routes through `apply`). A search over a `map`/`filter` prefix is a
; composition and does carry the gate, so the prefixed cases below use
; reorder-safe bodies.

; Heap elements read by the guard: a base string must not be freed under the
; predicate that measures it, nor under a later iteration's read.
(assert (= (any? (fn [s] (> (length s) 12))
                 ["a-heap-elem" "bb-heap-elem" "ccc-heap-elem" "d-heap-elem"])
           true) "any? over heap-string elements")
(assert (= (all? (fn [s] (> (length s) 10))
                 ["a-heap-elem" "bb-heap-elem" "ccc-heap-elem"]) true)
        "all? reading every heap element")
(assert (= (all? (fn [s] (> (length s) 11))
                 ["aa-heap-elem" "b-heap-elem" "ccc-heap-elem"]) false)
        "all? rejected by a heap element mid-walk")

; Heap struct elements: the predicate dereferences a heap field per element.
(assert (= (find-index (fn [r] (> (get r :v) 15)) [{:v 10} {:v 20} {:v 30}]) 1)
        "find-index reading a heap struct field per element")

; `find` hands a base element OUT of the loop. The recorded value is the base's
; own heap string, so the loop's `coll` binding must not free it under the result.
(def found
  (find (fn [s] (> (length s) 12))
        ["a-heap-elem" "bb-heap-elem" "ccc-heap-elem" "d-heap-elem"]))
(assert (= found "ccc-heap-elem")
        "find records the base's heap element as its answer")
(assert (= (length found) 13)
        "the recorded heap element is readable after the loop")

; The same, with a heap STRUCT answer whose field is read after the walk.
(def rec (find (fn [r] (> (get r :v) 15)) [{:v 10} {:v 20} {:v 30}]))
(assert (= (get rec :v) 20) "a heap struct answer survives the fused search")

; A base bound to a Var and read AFTER the search: the fused loop reads `coll` by
; index and must not consume or free the base.
(def base ["p-heap-elem" "qq-heap-elem" "rrr-heap-elem"])
(def hit (find (fn [s] (> (length s) 11)) base))
(assert (= hit "qq-heap-elem") "Var-base find over heap elements")
(assert (= (get base 0) "p-heap-elem")
        "the base Var survives the fused search (not consumed)")
(assert (= (any? (fn [s] (> (length s) 12)) base) true)
        "a second search over the same base")

; An undecided walk reads every element and answers the seed, with the whole base
; still live at the end.
(assert (= (find (fn [s] (> (length s) 19)) base) nil)
        "an undecided find answers nil")
(assert (= (get base 2) "rrr-heap-elem") "the base outlives an undecided walk")

; Over a `map` prefix a `find` records a value the LOOP minted — the transform's
; result — and hands it out past the loop, where a lone `find` records one the base
; owns. Every earlier iteration's transform result must die with its iteration,
; and the recorded one must outlive the walk.
(def made
  (find (fn [s] (= s "bb-heap-elem!"))
        (map (fn [s] (string s "!"))
             ["a-heap-elem" "bb-heap-elem" "c-heap-elem"])))
(assert (= made "bb-heap-elem!")
        "find over a map prefix records the transform's result")
(assert (= (length made) 13) "the recorded loop-minted value survives the loop")

; The prefix runs on every element, so the transforms past the decision mint and
; free after the answer is settled — under the accumulator that already holds one.
(assert (= (find (fn [s] (= (length s) 12))
                 (map (fn [s] (string s "!"))
                      ["a-heap-elem" "bb-heap-elem" "ccc-heap-elem"]))
           "a-heap-elem!")
        "an early decision still walks the remaining transforms")

; Over a `mapcat` prefix the recorded answer is a spliced element, so it must
; survive the per-element array it was read from.
(def spliced
  (find (fn [s] (string? s))
        (mapcat (fn [s] [(length s) (string s s)]) ["a-heap-elem" "b-heap-elem"])))
(assert (= spliced "a-heap-elema-heap-elem")
        "find over a mapcat prefix hands a spliced element out")

; A filter prefix over heap elements: the survivor the guard passes on is the
; base's own element, and `find-index` answers its position among the survivors.
(assert (= (find-index (fn [s] (= (length s) 13))
                       (filter (fn [s] (string? s))
                               [1 "a-heap-elem" "ccc-heap-elem"])) 1)
        "find-index over a heap filter prefix counts survivors")

; Heap values MINTED by the predicate on each element: a per-element temporary must
; not be freed under its own read, and must not outlive the iteration that made it.
(assert (= (any? (fn [s] (= (string "v" s) "vbb-heap-elem"))
                 ["a-heap-elem" "bb-heap-elem" "ccc-heap-elem"]) true)
        "a predicate minting a fresh heap value per element")

; The mutable-base decline still runs the stdlib op over heap elements, and the
; base stays readable afterwards.
(def @mbase @["a-heap-elem" "bb-heap-elem" "ccc-heap-elem"])
(assert (= (find (fn [s] (> (length s) 11)) mbase) "bb-heap-elem")
        "mutable-base find declines to the stdlib op")
(assert (= (get mbase 2) "ccc-heap-elem")
        "the mutable base survives the declined search")

; Loop the searches so repeated fused mints/frees exercise region-id churn: a stale
; element region would be reused and fault on a later pass. The `find` result is
; rebound each trip, so the previous answer's region is released under the next.
(def @acc 0)
(def @i 0)
(while (< i 50)
  (let [r (find (fn [s] (> (length s) 12))
                ["a-heap-elem" "bb-heap-elem" "ccc-heap-elem" "d-heap-elem"])]
    (when (= (length r) 13) (assign acc (+ acc 1))))
  (assign i (+ i 1)))
(assert (= acc 50) "repeated fused searches stay sound under region-id churn")

; The same for a prefixed loop, which mints a transform result PER ELEMENT and
; frees all but the recorded one — the churn a lone search never produces.
(def @pacc 0)
(def @j 0)
(while (< j 50)
  (let [r (find (fn [s] (= (length s) 13))
                (map (fn [s] (string s "!"))
                     ["a-heap-elem" "bb-heap-elem" "c-heap-elem"]))]
    (when (= r "bb-heap-elem!") (assign pacc (+ pacc 1))))
  (assign j (+ j 1)))
(assert (= pacc 50)
        "repeated prefixed searches stay sound under region-id churn")

(println "region-search-fuse-uaf: ok")
