(elle/epoch 22)
; audited: 2026-12-14
; The stdlib copy-scratch family: each shape's per-call rate beside its crest, the high-water mark's slope in its input size.
;
; docs/impl/memory.md
; docs/impl/region/diagnostics.md
;
; A stdlib walk that copies per step frees each copy at the step, or holds
; every copy to the call's return. A per-call rate reads 0 either way, so each
; shape here is read on two scales. `r:drive` reads the rate across calls, and
; `r:crest` the objects live inside one call per element of its input. A
; shape builds its own input, which costs a constant the crest cancels.
;
; `map` and `filter` take `wrap-add` and `wrap-big?`, named functions with a
; `block` body, which a fragment cannot close over, so the stdlib op runs. A
; lambda literal would fuse into a loop and gauge nothing of the op
; (docs/impl/dissolution.md).

(println "── folded suite: stdlib scratch ──")

; The first/rest walk over an array: each `(rest xs)` copies the tail into a
; fresh immutable array, the F1a shape the model names.
(defn walk-rest [xs n]
  (when (%not (%int? n)) (error :n))
  (if (empty? xs) n (walk-rest (rest xs) (%add n 1))))

(r:drive "walk-rest-array" (r:stmt-run (fn [j] (walk-rest [1 2 3 4 5 6 7 8] 0)))
         :on [r:objects r:regions])
(r:drive "take-array" (r:stmt-run (fn [j] (take 3 [1 2 3 4 5 6 7 8])))
         :on [r:objects r:regions])
(r:drive "drop-array" (r:stmt-run (fn [j] (drop 3 [1 2 3 4 5 6 7 8])))
         :on [r:objects r:regions])
; A string of 8 bytes or fewer lives in its value and builds nothing
; (docs/impl/inline.md). So each string shape below has a `-long` sibling that
; walks graphemes of 18 bytes, a family joined by U+200D, and reads the heap
; path. The short shape's rows pin the inline claim.
(def long-grapheme "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}")
(def long-walk (string/repeat long-grapheme 8))

; A walk over a string builds one grapheme per pass and nothing else, so the
; long sibling's allocation row is the string's length. The counter-factual, a
; walk by `rest`, also builds a view of the tail on each pass and reads twice
; that.
(r:drive "each-string"
         (r:stmt-run (fn [j]
                       (each g in "abcdefgh"
                         (string? g)))) :on [r:objects r:regions r:allocs])
(r:drive "each-string-long"
         (r:stmt-run (fn [j]
                       (each g in long-walk
                         (string? g)))) :on [r:objects r:regions r:allocs])
; A `break` leaves the walk with its cursor live. An offset cursor is an
; integer and holds nothing. The counter-factual, a cursor that holds the
; string, strands the string's region on every op. Only the long sibling's
; string has a region to strand.
(r:drive "each-string-break"
         (r:stmt-run (fn [j]
                       (each g in (string "abc" j)
                         (break g)))) :on [r:objects r:regions r:allocs])
(r:drive "each-string-break-long"
         (r:stmt-run (fn [j]
                       (each g in (string long-grapheme j)
                         (break g)))) :on [r:objects r:regions r:allocs])
; `map` and `filter` walk a string as `each` does. Each builds a grapheme a
; pass, its accumulator, and the frozen result, and a walk by `rest` adds a
; view a pass.
(r:drive "map-string" (r:stmt-run (fn [j] (map string? "abcdefgh")))
         :on [r:objects r:allocs])
(r:drive "map-string-long" (r:stmt-run (fn [j] (map string? long-walk)))
         :on [r:objects r:allocs])
(r:drive "filter-string" (r:stmt-run (fn [j] (filter string? "abcdefgh")))
         :on [r:objects r:allocs])
(r:drive "filter-string-long" (r:stmt-run (fn [j] (filter string? long-walk)))
         :on [r:objects r:allocs])

; The crest. Every shape hands back one object or none, so a crest above 0 is a
; copy the walk kept.
(r:crest "walk-rest-array" (fn [n] (walk-rest (range n) 0)))
(r:crest "take-array" (fn [n] (length (take n (range (* 2 n))))))
(r:crest "drop-array" (fn [n] (length (drop n (range (* 2 n))))))
(r:crest "each-string"
         (fn [n]
           (each g in (string/repeat "a" n)
             (string? g))))
(r:crest "each-string-long"
         (fn [n]
           (each g in (string/repeat long-grapheme n)
             (string? g))))
(r:crest "map-unfused" (fn [n] (length (map wrap-add (range n)))))
(r:crest "filter-unfused" (fn [n] (length (filter wrap-big? (range n)))))
