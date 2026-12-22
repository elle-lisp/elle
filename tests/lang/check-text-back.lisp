(elle/epoch 22)
; audited: 2026-12-21
; std/check: the choices the generators of text answer for a string, a code point and a keyword, and the values they answer none for.
; docs/stdlib/check/reflect.md
; docs/stdlib/check/text.md
;
; The counter-factual: a way back that named a code point by the class that
; holds it answers :other for a letter. Those choices replay to the same
; string, so a round trip passes them. And a way back that started a cluster
; at each code point answers two clusters for a CR and its LF. So the tests
; here name the choices of each value, beside the round trip.

(def check ((import "std/check")))

(defn replayed [g cs]
  "The value of the case of G whose draws answer the choices CS."
  (get (check:run g (fn [_] false) :choices cs :shrinks 0) :original))

(defn reflects [g v cs why]
  "Assert that G answers the choices CS for V, and that CS replays to V."
  (assert (= cs (check:reflect g v)) why)
  (assert (identical? v (replayed g cs))
          (string why ", and the choices replay to it")))

(defn makes-none [g vs why]
  "Assert that G answers nil for each value of VS."
  (each v in vs
    (assert (nil? (check:reflect g v)) (string why ": " v))))

(defn round-trips [g why]
  "Assert that each value G makes reflects to choices that replay to it."
  (assert (check:assert g
                        (fn [v]
                          (let [cs (check:reflect g v)]
                            (and cs (identical? v (replayed g cs)))))
                        :trials 300) why))

(def grave (string/from-codepoints [0x61 0x300]))
(def flag (string/from-codepoints [0x1F1E6 0x1F1E7]))
(def conjunct (string/from-codepoints [0x915 0x94D 0x915]))

; ── strings ───────────────────────────────────────────────────────────
(def text (check:string 3))
(reflects text "" [0] "no cluster is the count alone")
(reflects text "a" [1 0 0 0] "a head, its letter and a stop")
(reflects text "ab" [2 0 0 0 0 1 0] "each cluster in turn")
(reflects text " " [1 0 62 0] "a space goes back as :ascii, its first kind")
(reflects text grave [1 0 0 1 0 0 0] "a mark joins the letter before it")
(reflects text "\r\n" [1 12 0 0 1 0 0 0] "a CR and its LF are one cluster")
(reflects text "\r\r" [2 12 0 0 0 11 0 0 0]
          "a head is counted among the kinds that follow the state before it")
(reflects text flag [1 9 0 0 1 0 1 0] "two regional indicators are one cluster")
(let [cs (check:reflect text conjunct)]
  (assert (= [1 3 0 0 1] (slice cs 0 5))
          "a linker goes back as :extend, its first kind")
  (assert (= [conjunct 1] [(replayed text cs) (length (replayed text cs))])
          "and the consonant after it joins the same cluster"))
(makes-none text ["abcd" @"ab" :ab 3 nil ["a"]]
            "check:string makes a string of min to max clusters alone")
(makes-none (check:string 3 :min 2) ["a" ""] "and none under min")
(reflects (check:string 3 :min 2) "ab" [0 0 0 0 0 1 0]
          "the count is the count less min")

; ── one cluster ───────────────────────────────────────────────────────
(def cluster (check:grapheme))
(reflects cluster "a" [0 0 0] "a grapheme draws no count")
(reflects cluster flag [9 0 0 1 0 1 0] "a cluster of two code points")
(makes-none cluster ["ab" "" @"a" 0x61 nil]
            "check:grapheme makes a string of one cluster alone")

; ── code points ───────────────────────────────────────────────────────
(def any-point (check:codepoint))
(reflects any-point 0x61 [0 0] "a letter is :ascii and its place")
(reflects any-point 0x20 [0 62] "and so is a space")
(reflects any-point 0x0D [12 0 0] "a kind past :ascii draws a range and a place")
(makes-none any-point [-1 0xD800 0x110000 "a" 1.0 nil]
            "check:codepoint makes a scalar value alone")
(def marks (check:codepoint :cr :zwj))
(reflects marks 0x200D [1 0 0] "the class, then the code point")
(makes-none marks [0x61 0x0A] "and no code point of another class")
(def leads (check:codepoint :l))
(reflects leads 0x1101 [0 1] "one class draws no class")
(reflects leads 0xA960 [1 0] "the second range of the class")

; ── keywords ──────────────────────────────────────────────────────────
(def word (check:keyword 3))
(reflects word :d [0 3] "the count less min, then each letter")
(reflects word :abz [2 0 1 25] "three letters")
(makes-none word [:abcd :A :a1 "a" 'a nil]
            "check:keyword makes a keyword of min to max letters alone")
(makes-none (check:keyword 3 :min 2) [:a] "and none under min")

; ── every value a generator makes ─────────────────────────────────────
(round-trips (check:string 6) "each string reflects")
(round-trips (check:string 4 :min 2) "each string of a least count")
(round-trips cluster "each grapheme cluster")
(round-trips any-point "each code point of any class")
(round-trips (check:codepoint :extend :l :control) "each code point of a class")
(round-trips (check:keyword 5) "each keyword")

; ── an example of a run ───────────────────────────────────────────────
(let [r (check:run (check:string 8) (fn [s] (< (length s) 3))
                   :examples [(string "x\r\ny" grave)])]
  (assert (= [:example "aaa"] [(r :origin) (r :value)])
          "a string is an example of a run, and shrinks as a drawn one does"))

(println "check-text-back: all tests passed")
