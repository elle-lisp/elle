(elle/epoch 22)
; audited: 2026-12-20
; std/check: the strings, clusters, code points and keywords each choice sequence makes, what a sample holds, and how each shrinks.
; docs/stdlib/check/text.md
; docs/stdlib/check/arguments.md
;
; The counter-factual: a range drawn by its size puts three code points of
; :l in four in the first range, and a place drawn with no edge rarely ends a
; range. So the samples count both, and do not ask only that each comes.

(def check ((import "std/check")))
(include-file "check/parts.lisp")
(include-file "check/helpers.lisp")

(def grave (string/from-codepoints [0x61 0x300]))

; ── the value each choice sequence makes ──────────────────────────────
(assert (= ["" "a" grave "b" " " "aa"] (check:enumerate (check:string 2) 2))
        "string: the count, then each cluster")
(assert (= ["aa"] (check:enumerate (check:string 3 :min 2) 0))
        "string with :min: that many of the simplest cluster")
(assert (= ["a" grave "b" " "] (check:enumerate (check:grapheme) 1))
        "grapheme: a stop, a mark, the next letter, the next kind")
(assert (= [0x61 0x62 0x20] (check:enumerate (check:codepoint) 1))
        "codepoint: a, b, then the first of :other")
(assert (= [0x0D 0x200D] (check:enumerate (check:codepoint :cr :zwj) 1))
        "codepoint of two classes draws the class")
(assert (= [0x1F1E6 0x1F1E7]
           (check:enumerate (check:codepoint :regional-indicator) 1))
        "codepoint of one class of one range draws the place alone")
(assert (= [0x1100 0x1101 0xA960] (check:enumerate (check:codepoint :l) 1))
        "codepoint of a class of two ranges draws the range, then the place")
(assert (= [:a :b :c :aa :ab :ba :aaa] (check:enumerate (check:keyword 3) 2))
        "keyword: the count from 1, then each letter")
(assert (= [:aaa] (check:enumerate (check:keyword 3 :min 3) 0))
        "keyword with :min")

; ── what a sample holds ───────────────────────────────────────────────
(let [all (check:sample (check:string 6 :min 2) :seed 4 :count 300)]
  (assert (all? (fn [s] (= :string (type-of s))) all)
          "a sampled string is an immutable string")
  (assert (all? (fn [s] (<= 2 (length s) 6)) all)
          "its length is from :min to max")
  (assert (all? (fn [n] (hits? (map length all) n)) [2 3 4 5 6])
          "and a sample holds each length"))
(assert (all? (fn [s] (= 4 (length s)))
              (check:sample (check:string 4 :min 4) :seed 1 :count 300))
        "a :min of max makes that length on every case")
(assert (all? (fn [s] (= 1 (length s)))
              (check:sample (check:grapheme) :seed 2 :count 500))
        "a grapheme is one cluster")

(defn within? [class cp]
  (any? (fn [[lo hi]] (<= lo cp hi)) (cluster:ranges class)))

(defn share [xs pred]
  "How many of each hundred of XS meet PRED."
  (/ (* 100 (length (filter pred xs))) (length xs)))

(let [any-class (check:sample (check:codepoint) :seed 6 :count 2000)]
  (assert (all? (fn [cp]
                  (= [cp] (string/codepoints (string/from-codepoints [cp]))))
                any-class) "a sampled code point is a scalar value")
  (assert (< 70 (share any-class (fn [cp] (<= 0x20 cp 0x7E))) 80)
          "three in four are printable ASCII")
  (assert (any? (fn [cp] (> cp 0xFFFF)) any-class) "one is past the first plane")
  (assert (any? (fn [cp] (within? :control cp)) any-class)
          "and one is a control"))

(let [marks (check:sample (check:codepoint :extend :spacing-mark) :seed 7
                          :count 400)]
  (assert (all? (fn [cp] (or (within? :extend cp) (within? :spacing-mark cp)))
                marks) "a code point of two classes is in one of them")
  (assert (< 40 (share marks (fn [cp] (within? :extend cp))) 60)
          "and each class comes as often as the other"))

; :l holds 96 code points in its first range and 29 in its second.
(let [leads (check:sample (check:codepoint :l) :seed 8 :count 1000)]
  (assert (< 40 (share leads (fn [cp] (> cp 0xA000))) 60)
          "each range comes as often as the other, whatever it holds"))

; Each range of :lvt holds 27 code points: with no edge, 7 in a hundred
; would end a range, and with edges 19 do.
(let [ends (apply set (fold concat [] (cluster:ranges :lvt)))
      all (check:sample (check:codepoint :lvt) :seed 9 :count 1000)]
  (assert (< 14 (share all (fn [cp] (contains? ends cp))) 25)
          "the ends of a range are edges of the place"))

(let [all (check:sample (check:keyword 5 :min 2) :seed 3 :count 200)
      names (map string all)]
  (assert (all? keyword? all) "a sampled keyword is a keyword")
  (assert (all? (fn [n] (<= 2 (length n) 5)) names) "of :min to max letters")
  (assert (all? (fn [n] (all? (fn [cp] (<= 0x61 cp 0x7A)) (string/codepoints n)))
                names) "each from a to z")
  (assert (all? (fn [cp] (hits? (string/codepoints (string/join names "")) cp))
                [0x61 0x7A]) "and a sample holds both a and z"))

; ── how each shrinks ──────────────────────────────────────────────────
(each seed in [0 1 2 3 4]
  (let [r (check:run (check:string 8) (fn [s] (< (length s) 3)) :depth 0
                     :seed seed)]
    (assert (= ["aaa" [3 0 0 0 0 0 0 0 0 0]] [(r :value) (r :choices)])
            (string "seed " seed ": a long string shrinks to three of a")))
  (let [r (check:run (check:string 8)
                     (fn [s] (= (length s) (length (string/codepoints s))))
                     :depth 0 :seed seed)
        s (r :value)]
    (assert (= [1 2] [(length s) (length (string/codepoints s))])
            (string "seed " seed ": a cluster of several code points shrinks "
                    "to one cluster of two")))
  (let [r (check:run (check:keyword 8) (fn [k] (< (length (string k)) 3))
                     :depth 0 :seed seed)]
    (assert (= :aaa (r :value))
            (string "seed " seed ": a long keyword shrinks to :aaa"))))

; ── arguments ─────────────────────────────────────────────────────────
(each [name f why] in [["string" (fn [] (check:string 2 :min 3))
                        "string refuses a :min above max"]
                       ["string" (fn [] (check:string -1)) "and a max below 0"]
                       ["string" (fn [] (check:string "x"))
                        "and a max that is not an integer"]
                       ["codepoint" (fn [] (check:codepoint "cr"))
                        "codepoint refuses a class that is not a keyword"]
                       ["codepoint" (fn [] (check:codepoint :cr :vowel))
                        "and a keyword that names no class"]
                       ["keyword" (fn [] (check:keyword 2 :min 3))
                        "keyword refuses a :min above max"]
                       ["keyword" (fn [] (check:keyword 2 :min 0))
                        "and a :min of 0"]
                       ["keyword" (fn [] (check:keyword 0)) "and a max of 0"]]
  (let [err (raises f)]
    (assert (= :argument-error (err :error)) why)
    (assert (string/starts-with? (err :message) (string name ": "))
            (string "the message names " name))))

; ── no capability, and the submodule ──────────────────────────────────
(let [all (check:tuple (check:string 4) (check:grapheme) (check:codepoint)
                       (check:codepoint :extend) (check:keyword 4))
      r (check:run all (fn [_] true) :trials 20 :deny |:io :exec :ffi :ambient|)]
  (assert (r :passed) "the generators of text need no capability"))

(assert (= (check:enumerate (check:string 2) 2)
           (run:enumerate (text:string 2) 2))
        "the text submodule makes what the module makes")

(println "check-string: all tests passed")
