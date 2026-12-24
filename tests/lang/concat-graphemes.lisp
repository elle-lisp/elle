(elle/epoch 22)
; audited: 2026-12-23
; Each operation that puts strings together keeps the graphemes of every piece, and string/fuse alone lets them join.
; docs/strings.md
; docs/stdlib/check/text.md
;
; The trap: an operation that appends bytes keeps every byte and loses a
; grapheme, so a test that compares bytes, or that reads letters, passes it.
; Each property here states the whole answer, by a fold over the pieces.

(def check ((import "std/check")))

(def joiner "\u{2060}")
(def mark "\u{301}")

(defn apart [a b]
  "A and B put together as docs/strings.md says, by string/fuse alone."
  (if (string/joins? a b) (string/fuse a joiner b) (string/fuse a b)))

(defn all-apart [pieces]
  (fold apart "" pieces))

; Short pieces, because a seam is what these test and a long piece has one.
(def piece (check:unicode 2 :min 1))
(def pieces (check:array-of piece 6 :min 2))
(def pair-of (check:tuple (check:unicode 3 :min 1) (check:unicode 3 :min 1)))

; ── every operation gives the pieces apart ────────────────────────────

(defn putters-agree? [xs]
  "Whether each operation over the array XS answers what the fold answers."
  (let [want (all-apart xs)]
    (and (= want (string ...xs)) (= want (concat "" ...xs))
         (= want (freeze (concat @"" ...xs))) (= want (freeze (@string ...xs)))
         (= want (string/join xs "")) (= want (fold append "" xs)))))
(check:assert pieces
              (fn [xs]
                (check:cover 10 (not (= (all-apart xs) (string/fuse ...xs)))
                             :parted)
                (putters-agree? xs)) :trials 1000)
(assert (putters-agree? ["\r" "" "\n"]) "an empty piece parts nothing")
(assert (putters-agree? []) "and neither does none")

(check:assert (check:tuple pieces piece)
              (fn [[xs separator]]
                (let [woven @[]]
                  (each x in xs
                    (unless (empty? woven) (push woven separator))
                    (push woven x))
                  (= (string/join xs separator) (all-apart woven)))) :trials 500)

(check:assert (check:tuple piece (check:int 0 5))
              (fn [[s n]]
                (= (string/repeat s n) (all-apart (map (fn [_] s) (range n)))))
              :trials 500)

(check:assert pair-of
              (fn [[a b]]
                (= (string/format "{}{}|{}" a b a) (all-apart [a b "|" a])))
              :trials 500)

(assert (= (string/format "{:>3}" mark) (string "  " joiner mark))
        "string/format keeps its fill off the value")
(assert (= (string/format "{:<3}" "\u{600}") (string "\u{600}" joiner "  "))
        "on either side")

; ── what follows from it ──────────────────────────────────────────────

(check:assert pair-of
              (fn [[a b]]
                (let [graphemes (fn [s]
                                  (filter (fn [g] (not (= g joiner)))
                                    (->array s)))]
                  (check:cover 5 (string/joins? a b) :parted)
                  (= (graphemes (concat a b))
                     (concat (graphemes a) (graphemes b))))) :trials 500)
(check:assert (check:unicode 8)
              (fn [s]
                (all? (fn [i]
                        (and (= s (concat (slice s 0 i) (slice s i)))
                             (= s (string (slice s 0 i) (slice s i)))))
                      (range (+ 1 (length s))))) :trials 500)
(check:assert (check:tuple piece piece piece)
              (fn [[a b c]] (= (concat a (concat b c)) (concat (concat a b) c)))
              :trials 500)

; ── a mutable first argument changes in place ─────────────────────────

(each put-together in [append concat]
  (let [target @"a\r"]
    (assert (%identical? (put-together target "\nb") target)
            "an @string target is the answer")
    (assert (= (freeze target) (string "a\r" joiner "\nb"))
            "and holds the pieces apart"))
  (let [half @"🇺"]
    (put-together half half)
    (assert (= (freeze half) (string "🇺" joiner "🇺"))
            "an @string put after itself is read before it changes"))
  (let [source "a\r"]
    (put-together source "\nb")
    (assert (= source "a\r") "a string target stays as it was")))

; ── values that are not strings ───────────────────────────────────────

(assert (= (string "\u{600}" 1) (string "\u{600}" joiner "1"))
        "a rendered number is a piece too")
(assert (= (string [mark]) "[\u{301}]") "but one value renders as it is")

; ── string/fuse ───────────────────────────────────────────────────────

(check:assert pieces
              (fn [xs]
                (= (string/codepoints (string/fuse ...xs))
                   (fold concat [] (map string/codepoints xs)))) :trials 500)
(assert (= (string/fuse) "") "string/fuse of nothing is empty")
(assert (= (string/fuse "n: " 42 :k nil) (string "n: " 42 :k nil))
        "string/fuse renders a value as string does")
(assert (= (string/fuse "e" @"\u{301}" "x") "e\u{301}x") "a mark joins its base")
(each [name whole] in [["a vowel sign" "कि"]
                       ["a conjunct" "नमस्ते"] ["a flag" "🇫🇷"]
                       ["a family" "👨‍👩‍👧"]
                       ["jamo" "\u{1112}\u{1161}\u{11ab}"]]
  (assert (= whole
             (fold string/fuse ""
                   (map (fn [cp] (string/from-codepoints [cp]))
                        (string/codepoints whole))))
          (string name " typed one code point at a time comes back whole")))

; ── bytes in an @string ───────────────────────────────────────────────

(assert (= (freeze (@string (bytes 0xF0 0x9F) (bytes 0x91 0x8D))) "👍")
        "two bytes parts can hold one code point")
(assert (= (freeze (@string "e" (bytes mark))) "e\u{301}")
        "a bytes part joins the text beside it")
(assert (= (freeze (@string (bytes "e") "x" mark)) (string "ex" joiner mark))
        "and two string parts still stand apart")
