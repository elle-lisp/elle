(elle/epoch 22)
; audited: 2026-12-12
; A walk over a string claims the pages its result needs, as a walk over the same graphemes in an array does.
; docs/impl/inline.md
;
; Each grapheme a walk reads is a string of a few bytes, which lives in its
; value and claims no page. So filter over a string claims what filter over an
; array of the same graphemes claims: the pages of the array it answers.
;
; The counter-factual: a heap string per grapheme takes a region and a page of
; its own. Each walk over 24,000 graphemes then claims 24,000 pages, kept or
; not, and a filter that keeps its hits maps and unmaps a page per hit on every
; walk once the page cache is full.
;
; The traps. A compile claims pages for its working region, so the sidecar
; compiles each function on its first call, on the VM thread, and a warm-up
; walk makes that call before any reading. `arena/page-claims` is exact, so the
; bound is slack for the result array's growth, not for noise.

(def text (string/repeat "ab  c\n" 4000))
(def mutable-text (thaw text))
(def graphemes (->array text))
(assert (= (length graphemes) 24000) "the text holds 24,000 graphemes")

(def space? (fn [g] (= g " ")))
(def never (fn [_] false))

(defn claims [walk]
  "The pages one call of WALK claims, read after a warm-up call."
  (walk)
  (let [p0 (arena/page-claims)]
    (walk)
    (%sub (arena/page-claims) p0)))

(defn within-control? [what subject]
  (def control (claims (fn [] (filter space? graphemes))))
  (def measured (claims (fn [] (filter space? subject))))
  (assert (= (length (filter space? subject)) 8000)
          (string what " keeps every space"))
  (assert (< measured (+ 64 (* 2 control)))
          (string "filter over " what " claimed " measured " pages against "
                  control " over the same graphemes as an array")))

(within-control? "a string" text)
(within-control? "an @string" mutable-text)

(def kept-none (claims (fn [] (filter never text))))
(assert (< kept-none 64)
        (string "a filter that keeps nothing claimed " kept-none
                " pages over 24,000 graphemes"))

(println "string-walk-pages: ok")
