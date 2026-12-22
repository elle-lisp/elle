(elle/epoch 22)
; audited: 2026-12-20
; std/check: the states of a cluster join what length joins, and the clusters a string draws are the clusters get finds.
; docs/stdlib/check/text.md
;
; The counter-factual: a sample of strings rarely puts a ZWNJ beside a linker
; or a third regional indicator after a pair, so a wrong state passes a
; sampled check. The first test walks every word of three letters, with one
; letter for each way a kind moves a state.

(def check ((import "std/check")))
(include-file "check/parts.lisp")
(include-file "check/helpers.lisp")

; A letter is a kind and a code point of it. U+0300 is an InCB Extend,
; U+094D a linker, and U+200C an Extend that is neither.
(def letters
  [[:ascii 0x61] [:other 0xE9] [:extended-pictographic 0x1F600]
   [:incb-consonant 0x915] [:lv 0xAC00] [:lvt 0xAC01] [:l 0x1100] [:v 0x1161]
   [:t 0x11A8] [:regional-indicator 0x1F1E6] [:prepend 0x600] [:lf 0x0A]
   [:cr 0x0D] [:control 0x01] [:extend 0x300] [:extend 0x94D] [:extend 0x200C]
   [:incb-linker 0x94D] [:zwj 0x200D] [:spacing-mark 0x903]])

(defn counted [word]
  "How many clusters the states count in WORD, an array of letters."
  (var state :break)
  (var n 0)
  (each [kind cp] in word
    (unless (cluster:joins? state kind) (assign n (+ n 1)))
    (assign state (cluster:step state kind cp)))
  n)

(defn agrees? [word]
  "Whether the states count the clusters of WORD as length does."
  (= (counted word)
     (length (string/from-codepoints (map (fn [[_ cp]] cp) word)))))

(defn walk [depth word]
  "Assert that the states agree with length on WORD, and on WORD with each
   run of DEPTH letters or fewer after it."
  (unless (agrees? word)
    (assert false
            (string "the states count " (counted word) " clusters in " word)))
  (when (> depth 0)
    (each letter in letters
      (walk (- depth 1) (concat word [letter])))))

(walk 3 [])

; Each state that takes two letters to reach, then every two letters after
; it. A ZWNJ that leaves a conjunct open shows only in a word of four.
(each prefix in [[[:incb-consonant 0x915] [:incb-linker 0x94D]]
                 [[:incb-consonant 0x915] [:extend 0x200C]]
                 [[:incb-consonant 0x915] [:extend 0x300]]
                 [[:extended-pictographic 0x1F600] [:zwj 0x200D]]
                 [[:extended-pictographic 0x1F600] [:extend 0x300]]
                 [[:regional-indicator 0x1F1E6] [:regional-indicator 0x1F1E6]]]
  (walk 2 prefix))
(assert (check:assert (check:array-of (check:element letters) 8) agrees?
                      :trials 2000) "and on random words of eight letters")

; ── the cluster each choice sequence makes ────────────────────────────
(defn replayed [g choices]
  "The value G makes from a replay of CHOICES."
  (g ((source:replay choices) :draw)))

(defn bounds-of [g choices]
  "The bound of each draw G makes from a replay of CHOICES."
  (let [src (source:replay choices)]
    (g (src :draw))
    (((src :record)) :bounds)))

(each [choices cps what] in [[[] [0x61] "a, the simplest cluster"]
                             [[0 26] [0x41] "A follows z"]
                             [[0 62] [0x20] "a space follows 9"]
                             [[0 78] [0x3A] "a colon follows the slash"]
                             [[0 94] [0x7E] "the tilde is the last"]
                             [[12 0 0 1] [0x0D 0x0A]
                              "CR, then the LF that joins it"]
                             [[9] [0x1F1E6] "one regional indicator"]
                             [[9 0 0 1 0 1] [0x1F1E6 0x1F1E7] "a pair of them"]
                             [[6 0 0 4 0 0 2] [0x1100 0x1160 0x11A8]
                              "an L, a V and a T"]
                             [[2 0 0 3 0 0 1] [0xA9 0x200D 0xA9]
                              "an emoji, a ZWJ and an emoji"]
                             [[3 0 0 2 0 0 1] [0x915 0x94D 0x915]
                              "a consonant, a linker and a consonant"]
                             [[14] [0x300] "a mark alone, at the start"]
                             [[10 0 0 1] [0x600 0x61] "a Prepend and a letter"]]
  (let [g (replayed (text:grapheme) choices)]
    (assert (= cps (string/codepoints g)) (string choices " makes " what))
    (assert (= 1 (length g)) (string what " is one cluster"))))

(assert (= [18 95 5] (bounds-of (text:grapheme) []))
        "one ASCII code point draws its head, its code point and its stop")
(assert (= [18 1 1 1] (bounds-of (text:grapheme) [11]))
        "LF draws its range, its place and a stop too, so no cluster draws fewer")

; ── a head follows the state before it ────────────────────────────────
(def pairs (text:string 2))
(each [choices cps bounds what] in [[[2] [0x61 0x61] [3 18 95 5 14 95 5]
                                     "after a letter, no head is a mark"]
                                    [[2 12 0 0 0 11] [0x0D 0x0D]
                                     [3 18 1 1 2 17 1 1 2]
                                     "after a CR, no head is LF, so choice 11 is CR"]
                                    [[2 10] [0x600 0x0A] [3 18 15 6 16 3 1 1 1]
                                     "after a Prepend alone, a head is LF, CR or a control"]
                                    [[2 9 0 0 0 9] [0x1F1E6 0x600]
                                     [3 18 1 26 6 13 15 6 16]
                                     "after one regional indicator, no head is another"]
                                    [[2 11 0 0 0 14] [0x0A 0x300]
                                     [3 18 1 1 1 18 384 112 5]
                                     "after LF, a head is any kind, a mark among them"]]
  (let [s (replayed pairs choices)]
    (assert (= cps (string/codepoints s)) (string choices ": " what))
    (assert (= 2 (length s)) (string what ": two clusters"))
    (assert (= bounds (bounds-of pairs choices)) (string what ": the bounds"))))

; ── the clusters a string draws ───────────────────────────────────────
(defn whole? [xs]
  "Whether the string of the clusters XS breaks into XS."
  (let [s (string/join xs "")]
    (and (= (length xs) (length s))
         (all? (fn [i] (= (get xs i) (get s i))) (range (length xs))))))

(assert (check:assert (text:clusters 12) whole? :trials 3000)
        "cluster i of a string is (get s i)")
(assert (= (map (fn [xs] (string/join xs ""))
                (run:sample (text:clusters 6) :seed 9 :count 50))
           (run:sample (text:string 6) :seed 9 :count 50))
        "a string is its clusters, joined")

; ── what a sample reaches ─────────────────────────────────────────────
(defn in? [class cp]
  (any? (fn [[lo hi]] (<= lo cp hi)) (cluster:ranges class)))

(defn flat [xss]
  (let [out @[]]
    (each xs in xss
      (each x in xs
        (push out (string/codepoints x))))
    (freeze out)))

(def seen (flat (run:sample (text:clusters 8) :seed 5 :count 2000)))

(defn ends? [first-class last-class]
  "A test of a cluster of several code points by its first and its last."
  (fn [cps]
    (and (> (length cps) 1) (in? first-class (first cps))
         (in? last-class (last cps)))))

(each [what found?] in [["CR LF" (fn [cps] (= cps [0x0D 0x0A]))]
                        ["a pair of regional indicators"
                         (ends? :regional-indicator :regional-indicator)]
                        ["two emoji that a ZWJ joins"
                         (ends? :extended-pictographic :extended-pictographic)]
                        ["two consonants that a linker joins"
                         (ends? :incb-consonant :incb-consonant)]
                        ["an L and the vowel that joins it" (ends? :l :v)]
                        ["a Prepend and the letter it joins"
                         (ends? :prepend :other)]
                        ["a mark alone" (fn [cps] (in? :extend (first cps)))]
                        ["a letter and its mark" (ends? :other :extend)]]
  (assert (any? found? seen) (string "a sample reaches " what)))

(let [plain (length (filter (fn [cps]
                              (and (= 1 (length cps)) (<= 0x20 (first cps) 0x7E)))
                            seen))]
  ; A head is :ascii three times in four, and eight such clusters in nine
  ; stop there: about 68 in a hundred.
  (assert (< (* 60 (length seen)) (* 100 plain) (* 76 (length seen)))
          "about two clusters in three are one printable ASCII code point"))

(println "check-clusters: all tests passed")
