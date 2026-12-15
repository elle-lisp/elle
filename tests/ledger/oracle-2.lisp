(elle/epoch 22)
; audited: 2026-12-14
; The ledger of tests/impl/oracle.lisp, part 2: the stdlib scratch family, each shape's per-call rate beside its crest.
(producer "tests/impl/oracle.lisp")
; The crest's own live-growth row: a list of n pairs, whose high-water mark
; climbs one per element. A floor, voiding every crest when it reads flat.
["crest gauge (live-growth)" :crest :floor 0.5 :class :growth]
; The copy-scratch shapes (probe/scratch.lisp). A per-call rate reads 0
; whether a step's copy dies at the step or at the call's return; the crest
; tells the two apart. Every row is a control.
["walk-rest-array" :objects 0 :root :f1a]
["walk-rest-array" :regions 0 :root :f1a]
["walk-rest-array" :crest 0 :root :f1a]
["take-array" :objects 0 :root :f1a]
["take-array" :regions 0 :root :f1a]
["take-array" :crest 0 :root :f1a]
["drop-array" :objects 0 :root :f1a]
["drop-array" :regions 0 :root :f1a]
["drop-array" :crest 0 :root :f1a]
["each-string" :objects 0 :root :f1a]
["each-string" :regions 0 :root :f1a]
["each-string" :crest 0 :root :f1a]
; A walk over eight graphemes builds nothing: each grapheme is inline.
["each-string" :allocs 0]
; A break out of a string walk. Its string and its grapheme are inline.
["each-string-break" :objects 0]
["each-string-break" :regions 0]
["each-string-break" :allocs 0]
; A map and a filter over eight inline graphemes: the accumulator and
; the frozen result.
["map-string" :objects 0]
["map-string" :allocs 2]
["filter-string" :objects 0]
["filter-string" :allocs 2]
; Each sibling walks graphemes of 18 bytes, which live in regions: one
; grapheme a pass, and for map and filter the accumulator and the frozen
; result. A break builds its string and one grapheme.
["each-string-long" :objects 0 :root :f1a]
["each-string-long" :regions 0 :root :f1a]
["each-string-long" :crest 0 :root :f1a]
["each-string-long" :allocs 8]
["each-string-break-long" :objects 0]
["each-string-break-long" :regions 0]
["each-string-break-long" :allocs 2]
["map-string-long" :objects 0]
["map-string-long" :allocs 10]
["filter-string-long" :objects 0]
["filter-string-long" :allocs 10]
["map-unfused" :crest 0 :root :f1a]
["filter-unfused" :crest 0 :root :f1a]
