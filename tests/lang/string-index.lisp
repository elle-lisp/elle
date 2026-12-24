(elle/epoch 22)
; audited: 2026-12-24
; Each read of a string by grapheme index agrees with the array of its graphemes, on long text, on views and between writes.
; docs/strings.md
;
; `->array` segments the whole text from the first byte, so it is the answer
; each indexed read must give, whatever an earlier read learned.
;
; The trap: a string of a few graphemes tells nothing about a lookup that only
; long text gets. So each case repeats its text to thousands of bytes, and
; reads each index in order and then from the end.

(def check ((import "std/check")))

(def pieces (check:unicode 6 :min 1))

(defn long [piece]
  (string/repeat piece 150))

(defn reads-agree? [text graphemes i]
  "Whether each read of TEXT at index I answers what the array GRAPHEMES holds."
  (let [n (length graphemes)
        g (get graphemes i)]
    (and (= (get text i) g) (= (text i) g) (= (nth i text) g)
         (= (get text (- i n)) g) (= (string/find text g i) i)
         (= (->array (slice text i (+ i 3)))
            (->array (slice graphemes i (+ i 3)))))))

(defn agrees? [text]
  "Whether TEXT reads as the array of its graphemes at every index."
  (let* [graphemes (->array text)
         n (length graphemes)
         @ok (and (= (length text) n) (nil? (get text n))
                  (nil? (get text (- (- n) 1))) (= (get text n :none) :none))
         @i 0]
    (while (and ok (< i n))
      (assign
        ok
        (and (reads-agree? text graphemes i)
             (reads-agree? text graphemes (- n i 1))))
      (assign i (+ i 7)))
    (and ok (= (length text) n))))

(check:assert pieces (fn [s] (agrees? (long s))) :trials 60)
(check:assert pieces (fn [s] (agrees? (thaw (long s)))) :trials 60)

; ── Views ────────────────────────────────────────────────────────────

(defn views-agree? [piece]
  "Whether each view of a long text reads as an array, from a source that has
   been read and from one that has not."
  (let* [text (long piece)
         n (length (->array text))
         a (/ n 3)
         b (- n (/ n 5))]
    (and (agrees? (rest text)) (agrees? (slice text a b)) (agrees? text)
         (agrees? (rest text)) (agrees? (rest (rest text)))
         (agrees? (slice text a b)) (agrees? (slice (slice text a b) 1 -1)))))

(check:assert pieces views-agree? :trials 30)

; ── An @string between writes ────────────────────────────────────────

(defn writes-agree? [piece]
  "Whether an @string reads as an array after each write. A write that would
   join two graphemes raises and changes nothing, which the reads check too."
  (let* [s (thaw (long piece))
         middle (/ (length s) 2)]
    (all? (fn [write]
            (protect (write))
            (agrees? s))
          [(fn [] (put s middle "x")) (fn [] (push s "é"))
           (fn [] (insert s 1 "👋🏽")) (fn [] (remove s middle))
           (fn [] (pop s)) (fn [] (popn s 40)) (fn [] (put s 0 "y"))])))

(check:assert pieces writes-agree? :trials 30)
(assert (writes-agree? "abcdefg ") "an @string of ASCII")
(assert (writes-agree? "ab\r\n") "an @string of CR LF lines")

; A write to ASCII can bring a CR and an LF together with no new text at all.
(def crossed (thaw (string (string/repeat "a" 100) "\rx\n")))
(assert (= (length crossed) 103) "a CR and an LF apart are two graphemes")
(remove crossed 101)
(assert (= (length crossed) 101) "a CR and an LF that meet are one grapheme")
(assert (= (get crossed 100) "\r\n") "and the index finds them whole")
(assert (agrees? crossed) "and every index agrees")

; ── What a search answers ────────────────────────────────────────────

(def needles (string (string/repeat "é👋🏽" 300) "z"))
(assert (= (string/find needles "z") 600) "a search answers a grapheme index")
(assert (= (string/find needles "z" 599) 600) "from an offset too")
(assert (nil? (string/find needles "z" 601)) "and nothing past the last match")
(assert (nil? (string/find needles "🏽"))
        "a match inside a grapheme has no grapheme index")
(assert (= (string/find needles "z" 600) 600) "and the same when asked again")
