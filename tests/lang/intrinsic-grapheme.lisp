(elle/epoch 22)
; audited: 2026-12-06
;; %grapheme-at and %grapheme-end: silent reads by byte offset over a proven string or @string.
;; docs/intrinsics.md
;; docs/strings.md
;;
;; A call-position site proves a string or an @string and an integer offset,
;; or does not compile. Each op is total on every integer, so a proven site
;; cannot raise. A bare op is a native that checks its operands at run time.

(def wave "a👋🏽b")

; ── Reads in call position ────────────────────────────────────────────

(assert (= (%grapheme-at wave 0) "a") "offset 0 reads the first grapheme")
(assert (= (%grapheme-end wave 0) 1) "the first grapheme ends at byte 1")
(assert (= (%grapheme-at wave 3) "👋🏽")
        "an offset inside a grapheme reads that whole grapheme")
(assert (= (%grapheme-end wave 3) 9) "that grapheme ends at byte 9")
(assert (nil? (%grapheme-at wave 10)) "no grapheme starts at the end")
(assert (= (%grapheme-end wave 10) 10) "at the end, the end is the size")
(assert (nil? (%grapheme-at wave 99)) "no grapheme lies past the end")
(assert (= (%grapheme-end wave 99) 10) "past the end, the end is the size")

(def word @"a👋🏽b")
(assert (= (%grapheme-at word 1) "👋🏽") "an @string reads as a string does")
(assert (= (%grapheme-end word 1) 9)
        "and its grapheme ends where a string's does")

; ── Before the start ──────────────────────────────────────────────────

(assert (nil? (%grapheme-at wave -1)) "no grapheme holds a negative offset")
(assert (= (%grapheme-end wave -1) 0) "before the start, the end is the start")
(assert (nil? (%grapheme-at word -9223372036854775808))
        "the least integer holds no grapheme of an @string")
(assert (= (%grapheme-end word -9223372036854775808) 0)
        "and its end is the start")
(assert (nil? (%grapheme-at "" 0)) "an empty string holds no grapheme")
(assert (= (%grapheme-end "" 0) 0) "an empty string ends at 0")

; ── A proven walk is silent ───────────────────────────────────────────

(defn graphemes-of-wave []
  "The graphemes of a fixed string, read by a walk that cannot raise."
  (silent!)
  (let [@offset 0
        @g (%grapheme-at "a👋🏽b" 0)
        seen @[]]
    (while (%not (%nil? g))
      (%push-array-mut seen g)
      (assign offset (%grapheme-end "a👋🏽b" offset))
      (assign g (%grapheme-at "a👋🏽b" offset)))
    seen))
(assert (= (freeze (graphemes-of-wave)) ["a" "👋🏽" "b"])
        "a silent walk reads one grapheme per step")

; ── What does not compile ─────────────────────────────────────────────

(defn refusal [src]
  "The message of the compile error SRC raises, or the empty string."
  (let [[ok? err] (protect (compile/whole-module src "<grapheme>"))]
    (if ok? "" (get err :message))))

(assert (string/contains? (refusal "(defn f [s] (%grapheme-at s 0))")
                          "%grapheme-at: container argument is not a statically-proven string or @string")
        "an operand nothing proves is refused")
(assert (string/contains? (refusal "(%grapheme-end [1 2] 0)")
                          "%grapheme-end: container argument is not a statically-proven string or @string")
        "an array is refused")
(assert (string/contains? (refusal "(%grapheme-at \"ab\" 1.5)")
                          "%grapheme-at: the offset is not a proven int (inferred: float)")
        "a float offset is refused")
(assert (string/contains? (refusal "(defn f [n] (%grapheme-end \"ab\" n))")
                          "%grapheme-end: the offset is not a proven int")
        "an offset nothing proves is refused")
(assert (= ""
           (refusal "(defn f [s n] (%grapheme-at s n))\n(f \"ab\" 1)\n(f \"cd\" 0)"))
        "callers that pass a string and an integer prove the site")

; ── Bare ops check at run time ────────────────────────────────────────

(def at %grapheme-at)
(def end %grapheme-end)

(assert (= (at wave 3) "👋🏽") "a bare %grapheme-at reads as the site does")
(assert (= (end word 3) 9) "a bare %grapheme-end reads as the site does")
(assert (nil? (at wave -1)) "a bare op is total on a negative offset")
(assert (= (end wave -1) 0) "and ends it at the start")
; The trap: a call through a bare op is inferred silent, as the op is, so its
; error inside a function body ends the program. These protect at the top level.
(assert (= (get (last (protect (at [1 2] 0))) :error) :type-error)
        "a bare op refuses a value that is not a string")
(assert (= (get (last (protect (end wave 1.5))) :error) :type-error)
        "a bare op refuses an offset that is not an integer")
