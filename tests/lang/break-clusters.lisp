(elle/epoch 22)
; audited: 2026-12-21
; length breaks a string as the classes of string/break-ranges say, at both ends of each range of each class.
; docs/unicode.md
;
; The counter-factual: tables of another Unicode version, or two classes
; filed under each other's names, pass every check of a range's shape. The
; claims here tell each class from every other by what length does.

(unicode! 17)

(defn clusters [cps]
  (length (string/from-codepoints cps)))

(defn each-end [class check]
  "Call check with each end of each range of the class."
  (each r in (string/break-ranges class)
    (let [[lo hi] r]
      (check lo)
      (check hi))))

(defn claim [class rule want cluster-of]
  "Assert that (cluster-of x) makes want clusters for each end x of the class."
  (each-end class
            (fn [x]
              (assert (= want (clusters (cluster-of x)))
                      (string class " " rule ": " x)))))

(def a 0x61)
(def acute 0x301)
(def zwj 0x200D)
(def face 0x1F600)
(def ka 0x915)
(def virama 0x94D)
(def lead 0x1100)
(def vowel 0x1161)
(def trail 0x11A8)

; What joins the cluster before it, and what does not.
(each class in [:extend :zwj :spacing-mark]
  (claim class "joins the cluster before it" 1 (fn [x] [a x])))
(each class in [:cr :lf :control :prepend :regional-indicator :l :v :t :lv :lvt
                :extended-pictographic :incb-consonant :other]
  (claim class "starts a cluster after a letter" 2 (fn [x] [a x])))

; An Extend keeps an emoji sequence whole, and a SpacingMark ends it.
(claim :extend "stands between an emoji and its ZWJ" 1
       (fn [x] [face x zwj face]))
(claim :spacing-mark "ends an emoji sequence" 2 (fn [x] [face x zwj face]))

; A control is a cluster alone: nothing joins it from either side.
(each class in [:cr :lf :control]
  (claim class "takes no mark" 3 (fn [x] [a x acute])))

(claim :prepend "joins the cluster after it" 1 (fn [x] [x a]))
(claim :other "joins no letter after it" 2 (fn [x] [x a]))

(claim :regional-indicator "pairs with itself" 1 (fn [x] [x x]))
(claim :regional-indicator "pairs once" 2 (fn [x] [x x x]))
(claim :other "does not pair with itself" 2 (fn [x] [x x]))

; Hangul: L joins L, V, LV and LVT. LV and V join V and T. LVT and T join T.
(claim :l "joins a vowel" 1 (fn [x] [x vowel]))
(claim :l "joins no trailing jamo" 2 (fn [x] [x trail]))
(claim :v "joins a leading jamo before it" 1 (fn [x] [lead x]))
(claim :v "joins a vowel before it" 1 (fn [x] [vowel x]))
(claim :v "joins a trailing jamo" 1 (fn [x] [x trail]))
(claim :t "joins a vowel before it" 1 (fn [x] [vowel x]))
(claim :t "joins no leading jamo before it" 2 (fn [x] [lead x]))
(claim :t "joins no vowel after it" 2 (fn [x] [x vowel]))
(claim :lv "joins a leading jamo before it" 1 (fn [x] [lead x]))
(claim :lv "joins no vowel before it" 2 (fn [x] [vowel x]))
(claim :lv "joins a vowel" 1 (fn [x] [x vowel]))
(claim :lvt "joins a leading jamo before it" 1 (fn [x] [lead x]))
(claim :lvt "joins no vowel" 2 (fn [x] [x vowel]))
(claim :lvt "joins a trailing jamo" 1 (fn [x] [x trail]))

; A ZWJ joins two emoji, and a virama joins two consonants.
(claim :extended-pictographic "joins itself across a ZWJ" 1 (fn [x] [x zwj x]))
(claim :other "does not join itself across a ZWJ" 2 (fn [x] [x zwj x]))
(claim :incb-consonant "joins itself across a virama" 1 (fn [x] [x virama x]))
(claim :other "does not join itself across a virama" 2 (fn [x] [x virama x]))

; The overlays: a linker joins two consonants, and an InCB Extend may stand
; beside the linker. An Extend that is neither breaks the conjunct.
(claim :incb-linker "links two consonants" 1 (fn [x] [ka x ka]))
(claim :incb-extend "links no consonants" 2 (fn [x] [ka x ka]))
(claim :incb-extend "stands beside a linker" 1 (fn [x] [ka x virama ka]))

(defn within? [ranges cp]
  (any? (fn [[lo hi]] (<= lo cp hi)) ranges))

(let [linkers (string/break-ranges :incb-linker)
      beside (string/break-ranges :incb-extend)]
  (each-end :extend (fn [x]
                      (let [linker? (within? linkers x)
                            beside? (or linker? (within? beside x))]
                        (assert (= (if linker? 1 2) (clusters [ka x ka]))
                                (string "an Extend links consonants when it is a linker: "
                                        x))
                        (assert (= (if beside? 1 2) (clusters [ka x virama ka]))
                                (string "an Extend stands beside a linker when InCB says so: "
                                        x))))))

(println "break-clusters: all tests passed")
