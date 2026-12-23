(elle/epoch 22)
; audited: 2026-12-23
; std/check: the strings check:unicode makes from each choice sequence, how often their graphemes meet, and how each shrinks.
; docs/stdlib/check/text.md
; docs/stdlib/check/arguments.md
; docs/stdlib/check/reflect.md
;
; The counter-factual: a generator that draws each code point by the weights
; of check:string also makes strings of any code points, and passes every test
; here but the shares. So the samples count the kinds and the joiners.

(def check ((import "std/check")))
(include-file "check/helpers.lisp")

(def joiner "\u{2060}")

(defn made [g choices]
  "The value of the case of G whose draws answer CHOICES."
  (get (check:run g (fn [_] false) :choices choices :shrinks 0) :original))

; ── the value each choice sequence makes ──────────────────────────────
(def text (check:unicode 3))
(assert (= ["" "a" "b" " " "aa"] (check:enumerate (check:unicode 2) 2))
        "the count, then each code point, letters first")
(assert (= ["aa"] (check:enumerate (check:unicode 3 :min 2) 0))
        "with :min, that many of the simplest code point")
(assert (= joiner (made text [1 18 0 0])) "the last choice is the joiner")
(assert (= ["\r\n" 1]
           [(made text [2 12 0 0 11 0 0]) (length (made text [2 12 0 0 11 0 0]))])
        "a CR and an LF join as they fall")

; ── what a sample holds ───────────────────────────────────────────────
(def sampled (check:sample (check:unicode 8 :min 2) :seed 4 :count 1000))
(def points (string/codepoints (string/join sampled "")))
(assert (all? (fn [s] (= :string (type-of s))) sampled)
        "a sampled string is an immutable string")
(assert (all? (fn [s] (<= 2 (length (string/codepoints s)) 8)) sampled)
        "it holds from :min to max code points")
(assert (any? (fn [s] (< (length s) 2)) sampled) "though it can be one cluster")

(defn share [pred]
  "How many of each hundred of the sampled code points meet PRED."
  (/ (* 100 (length (filter pred points))) (length points)))

(defn holder [class]
  "Whether a code point is in the break class CLASS."
  (let [ranges (string/break-ranges class)]
    (fn [cp] (any? (fn [[lo hi]] (<= lo cp hi)) ranges))))

(assert (< 20 (share (fn [cp] (= cp 0x2060))) 30)
        "a joiner comes one time in four")
(each class in [:cr :lf :zwj :spacing-mark :prepend :regional-indicator :l :t
                :lv :lvt :extended-pictographic]
  (assert (< 2 (share (holder class)) 7)
          (string "one code point in 24 is " class)))

; ── how each shrinks ──────────────────────────────────────────────────
(each seed in [0 1 2 3 4]
  (let [r (check:run (check:unicode 8)
                     (fn [s] (< (length (string/codepoints s)) 3)) :depth 0
                     :seed seed)]
    (assert (= "aaa" (r :value))
            (string "seed " seed ": a long string shrinks to three of a")))
  (let [r (check:run (check:unicode 8)
                     (fn [s] (= (length s) (length (string/codepoints s))))
                     :depth 0 :seed seed)]
    (assert (= 2 (length (string/codepoints (r :value))))
            (string "seed " seed ": two that join shrink to those two"))))

; ── going back ────────────────────────────────────────────────────────
(assert (= [0] (check:reflect text "")) "no code point is the count alone")
(assert (= [2 0 0 0 1] (check:reflect text "ab")) "a kind and a place for each")
(assert (= [1 18 0 0] (check:reflect text joiner))
        "the joiner is its own choice")
(assert (= [2 12 0 0 11 0 0] (check:reflect text "\r\n"))
        "each code point goes back alone")
(assert (= [0 0 0 0 1] (check:reflect (check:unicode 3 :min 2) "ab"))
        "the count is the count less min")
(each v in ["abcd" @"ab" :ab 3 nil ["a"]]
  (assert (nil? (check:reflect text v))
          (string "no case is more than max code points, or no string: " v)))
(assert (nil? (check:reflect (check:unicode 3 :min 2) "a")) "or under min")
(check:assert (check:unicode 6)
              (fn [s]
                (let [cs (check:reflect (check:unicode 6) s)]
                  (and cs (= s (made (check:unicode 6) cs))))) :trials 300)
(let [r (check:run (check:unicode 8) (fn [s] (< (length s) 3))
                   :examples ["x\r\nyz"])]
  (assert (= [:example "aaa"] [(r :origin) (r :value)])
          "a string from a report is an example of a run"))

; ── arguments ─────────────────────────────────────────────────────────
(each [f why] in [[(fn [] (check:unicode 2 :min 3)) "a :min above max"]
                  [(fn [] (check:unicode -1)) "a max below 0"]
                  [(fn [] (check:unicode "x")) "a max that is not an integer"]]
  (let [err (raises f)]
    (assert (= :argument-error (err :error)) (string "unicode refuses " why))
    (assert (string/starts-with? (err :message) "unicode: ")
            "and the message names unicode")))

(assert (get (check:run (check:unicode 4) (fn [_] true) :trials 20
                        :deny |:io :exec :ffi :ambient|) :passed)
        "the generator needs no capability")
