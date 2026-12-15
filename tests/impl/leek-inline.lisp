(elle/epoch 22)
; audited: 2026-12-14
; Leek holds a string the host keeps inline as an immediate: no step makes a region for it, and no template is one.
; src/leek/overview.md
; src/leek/rules.md
; docs/impl/inline.md
;
; The counter-factuals: a leek that made a leaf of every string would give the
; ValueConst of "ab" a region of the outside, would run the template "ab", and
; would stop at the array template ["ab"] with :no-rule. Such a leek would
; also make a region for each grapheme that `first` and `string` answer, and
; would read the two equal graphemes `@array` holds back as one region. A
; leek that read :embeds before it asked whether a result is inline would stop
; the string over one byte. A leek that knew an inline string by its length
; would stop the template of a short heap string with :bad-operand, and a leek
; that copied it would hold an inline string in a leaf.

(def {:call-of call-of
      :const-of const-of
      :expect-run expect-run
      :expect-stop expect-stop
      :leek leek
      :length-of length-of
      :native-of native-of
      :ref-of ref-of
      :release release
      :returning returning
      :run-of run-of
      :stop-of stop-of
      :template-of template-of
      :value-of value-of} ((import "../lang/leek/helpers")))

(defn expect-alone [answer result regions what]
  "Assert that leek's ANSWER returned RESULT, gave no verdict, and made
   REGIONS regions."
  (expect-run answer result [] what)
  (assert (= regions (length (get answer :regions [])))
          (string what ": the regions")))

(expect-alone (leek (returning [(value-of 0 "ab")] 0)) "ab" 0
              "a ValueConst of an inline string writes it, and makes no region")

(expect-stop (stop-of [(template-of 0 "ab")] 0) :bad-operand
             :materialize-const [nil 0] nil
             "a template that is an inline string")

; with-traits keeps its string on the heap, but a copy of it is inline.
(expect-stop (stop-of [(template-of 0 (with-traits "ab" {:Tag {}}))] 0) :no-rule
             :materialize-const [nil 0] nil
             "a template that is a short string on the heap")

(expect-alone (run-of (returning [(template-of 0 ["ab"])  ; 0  region 0
                                  (ref-of :array-mut-ref-or-nil 1 0 0)  ; 1
                                  (release 0)] 1))  ; 2
              "ab" 1 "an array template of an inline string")

(expect-alone (run-of (returning [(template-of 0 "abc, a leaf of text")  ; 0
                                  (native-of 1 "first")  ; 1
                                  (call-of 2 1 [0])  ; 2  g, inline
                                  (release 0)] 2))  ; 3
              "a" 1 "the grapheme first answers for a leaf is inline")

(expect-alone (run-of (returning [(const-of 0 1)  ; 0
                                  (const-of 1 :a)  ; 1
                                  (native-of 2 "string")  ; 2
                                  (call-of 3 2 [0 1])] 3))  ; 3
              "1a" 0 "a short string a native makes fresh is inline")

(expect-alone (run-of (returning [(const-of 0 1)  ; 0
                                  (const-of 1 :a)  ; 1
                                  (native-of 2 "string")  ; 2
                                  (call-of 3 2 [0 1])  ; 3  s
                                  (call-of 4 2 [0 1])  ; 4  t, equal to s
                                  (native-of 5 "@array")  ; 5
                                  (call-of 6 5 [3 4])  ; 6  a, region 0
                                  (length-of 7 6)  ; 7
                                  (release 6)] 7))  ; 8
              2 1 "an array holds two equal inline strings")

; string decodes bytes in place, but its inline result lies over nothing.
(expect-alone (run-of (returning [(template-of 0 (bytes "a"))  ; 0  b, region 0
                                  (native-of 1 "string")  ; 1
                                  (call-of 2 1 [0])  ; 2  inline
                                  (release 0)] 2))  ; 3
              "a" 1 "a string over one byte is inline")

(println "leek-inline: ok")
