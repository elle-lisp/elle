(elle/epoch 22)
; audited: 2026-12-21
; string/break-ranges answers each UAX #29 class as ranges of scalar values, and the classes partition them.
; docs/unicode.md
;
; The counter-factual: a class answered as ranges that touch holds the same
; code points and passes every check of membership. The checks of shape
; hold each class to ranges with a gap between them, and
; tests/lang/break-clusters.lisp checks each class against length.

(unicode! 17)

(def partition
  [:cr :lf :control :extend :zwj :spacing-mark :prepend :regional-indicator :l
   :v :t :lv :lvt :extended-pictographic :incb-consonant :other])
(def overlays [:incb-linker :incb-extend])

; The classes Unicode states in a line.

(assert (= (string/break-ranges :cr) [[0x0D 0x0D]]) "CR is one code point")
(assert (= (string/break-ranges :lf) [[0x0A 0x0A]]) "LF is one code point")
(assert (= (string/break-ranges :zwj) [[0x200D 0x200D]]) "ZWJ is one code point")
(assert (= (string/break-ranges :regional-indicator) [[0x1F1E6 0x1F1FF]])
        "the regional indicators are one range")
(assert (= (string/break-ranges :l) [[0x1100 0x115F] [0xA960 0xA97C]])
        "the leading jamo")
(assert (= (string/break-ranges :t) [[0x11A8 0x11FF] [0xD7CB 0xD7FB]])
        "the trailing jamo")

; A Hangul syllable block holds 399 LV syllables, 28 code points apart, and
; the 27 LVT syllables after each.
(let [lv (string/break-ranges :lv)
      lvt (string/break-ranges :lvt)]
  (assert (= (length lv) 399) "399 LV syllables")
  (assert (= (length lvt) 399) "399 runs of LVT syllables")
  (assert (= (get lv 0) [0xAC00 0xAC00]) "the first LV syllable")
  (assert (= (get lv 1) [0xAC1C 0xAC1C]) "the second, 28 on")
  (assert (= (get lvt 0) [0xAC01 0xAC1B]) "the first run of LVT syllables")
  (assert (= (last lvt) [0xD789 0xD7A3]) "the last run ends the block"))

(defn scalars? [[lo hi]]
  "True when the range holds scalar values alone."
  (and (<= 0 lo hi 0x10FFFF) (or (< hi 0xD800) (> lo 0xDFFF))))

(defn apart? [ranges]
  "True when the ranges ascend and no two touch."
  (first (fold (fn [[ok? prev] [lo hi]] [(and ok? (> lo (inc prev))) hi])
               [true -2] ranges)))

(each class in [...partition ...overlays]
  (let [ranges (string/break-ranges class)]
    (assert (not (empty? ranges)) (string "a class holds a code point: " class))
    (assert (all? scalars? ranges)
            (string "a range holds scalar values alone: " class))
    (assert (apart? ranges)
            (string "the ranges ascend and no two touch: " class))))

; Sorted together, the partition's ranges run from 0 to 0x10FFFF with no
; overlap and one gap, the surrogates. So each scalar value is in one class.
(let [all (sort-by first (concat ...(map string/break-ranges partition)))
      [whole? end] (fold (fn [[ok? prev] [lo hi]]
                           [(and ok?
                                 (= lo (if (= prev 0xD7FF) 0xE000 (inc prev))))
                            hi]) [true -1] all)]
  (assert whole?
          "the partition leaves no gap but the surrogates, and no overlap")
  (assert (= end 0x10FFFF) "the partition reaches the last scalar value"))

(defn within? [ranges cp]
  (any? (fn [[lo hi]] (<= lo cp hi)) ranges))

(defn in-class? [class cp]
  (within? (string/break-ranges class) cp))

(assert (in-class? :extend 0x94D) "the Devanagari virama is an Extend")
(assert (in-class? :incb-linker 0x94D) "and a linker")
(assert (in-class? :incb-extend 0x200D) "ZWJ may stand beside a linker")
(assert (not (in-class? :incb-extend 0x94D)) "a linker is no InCB Extend")
(assert (in-class? :extend 0x10EFA) "U+10EFA is an Extend in Unicode 17")

(defn refusal [x]
  (let [[ok? err] (protect (string/break-ranges x))]
    (if ok? :no-error (err :error))))

(each bad in ["cr" 13 nil [:cr] 'cr]
  (assert (= :type-error (refusal bad))
          (string "a class is a keyword: " (type-of bad))))
(each bad in [:vowel :any :CR :extended :incb]
  (assert (= :argument-error (refusal bad))
          (string "a keyword that names no class: " bad)))
(let [[ok? err] (protect (string/break-ranges :vowel))]
  (assert (string/contains? (err :message) "spacing-mark")
          "the refusal lists the classes"))

(println "break-ranges: all tests passed")
