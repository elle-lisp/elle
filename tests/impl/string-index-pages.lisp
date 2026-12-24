(elle/epoch 22)
; audited: 2026-12-24
; The pages a loop of indexed reads claims: a fraction of the text, once, and no more for each write between them.
; docs/impl/graphemes.md
; docs/impl/mutable.md
;
; The counter-factuals: an index that keeps an offset per grapheme claims twice
; the bytes of this text, and one built anew after each write claims an
; extent per write that lasts as long as the @string.
;
; The sidecar compiles each function on its first call, on the VM thread, and
; the warm-up makes that call, so no compile lands inside a reading.

(defn claims [walk text]
  "The pages one call of WALK claims on TEXT, read after a warm-up on another."
  (walk (string/repeat "ü" 5000))
  (let [p0 (arena/page-claims)]
    (walk text)
    (%sub (arena/page-claims) p0)))

(defn read-each [text]
  (let [n (length text)
        @i 0]
    (while (< i n)
      (get text i)
      (assign i (inc i)))))

; The page of a claim is the machine's own, so the bound is a share of what the
; text itself claims.
(def p0 (arena/page-claims))
(def text (string/repeat "é" 20000))
(def text-pages (%sub (arena/page-claims) p0))
(def map-pages (claims read-each text))
(assert (<= map-pages text-pages)
        (string "a loop over every index claimed " map-pages
                " pages against the text's " text-pages))
(def again (claims read-each text))
(assert (<= again 8)
        (string "a second loop over the same text claimed " again " pages"))

(defn write-and-read [text]
  "Write TEXT's copy and read it at both ends, over and over."
  (let [s (thaw text)
        @i 0]
    (while (< i 400)
      (put s 10 (if (even? i) "é" "ö"))
      (get s 4990)
      (get s 4980)
      (assign i (inc i)))))
(def rewritten (claims write-and-read (string/repeat "é" 5000)))
(assert (<= rewritten 64)
        (string "400 writes, each read after, claimed " rewritten " pages"))

(println "string-index-pages: ok")
