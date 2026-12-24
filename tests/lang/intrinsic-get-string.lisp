(elle/epoch 22)
; audited: 2026-12-24
; %get reads a proven string by grapheme index, whatever the length of the string or of the grapheme.
; docs/intrinsics.md
; docs/strings.md

(assert (= (%get "abc" 1) "b") "a short string")
(assert (= (%get "a string past eight bytes" 2) "s") "a long string")
(assert (= (%get "a👨‍👩‍👧‍👦b" 1) "👨‍👩‍👧‍👦")
        "a grapheme past eight bytes")
(assert (nil? (%get "abc" 3)) "no grapheme lies at the end")
(assert (nil? (%get "abc" -1)) "and none at a negative index")

; A function called this often runs compiled where the build has a JIT.
(defn second-of-both []
  [(%get "abc" 1) (%get "né: a string past eight bytes" 1)])
(def @calls 0)
(while (< calls 3000)
  (assert (= (second-of-both) ["b" "é"]) "each call answers the same")
  (assign calls (inc calls)))
