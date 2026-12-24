(elle/epoch 22)
; audited: 2026-12-24
; put and insert take a value exactly when the whole text, written anew, holds the graphemes the write names and no others.
; docs/strings.md
;
; A write may decide by the graphemes beside it, and the property decides by
; the whole text. The covers fail the run when the text stops drawing values
; that a neighbor joins.

(def check ((import "std/check")))

(def values
  ["x" "" "xy" "\r" "\n" "\r\n" "\u{301}" "\u{200D}" "👩" "👨\u{200D}"
   "🇺" "🇺🇸" "क्" "ष" "\u{2060}"])

(defn attempt [write]
  "What WRITE answers, as a string, or :refused."
  (let [[ok? answer] (protect (write))]
    (cond
      ok? (freeze answer)
      (= (get answer :error) :argument-error) :refused
      (error answer))))

(defn expected [before value after]
  "The text of the write, when it holds exactly the graphemes of BEFORE, VALUE
   as one, and the graphemes of AFTER. Otherwise :refused."
  (let [want (concat before [value] after)
        text (string/from-codepoints (apply concat
                                       (map string/codepoints (concat [""] want))))]
    (if (= (->array text) want) text :refused)))

(defn writes-as-the-whole-text-does? [s]
  (let* [graphemes (->array s)
         n (length graphemes)
         @ok true
         @refused 0]
    (each value in values
      (let [@i 0]
        (while (and ok (< i n))
          (let* [before (slice graphemes 0 i)
                 put-text (expected before value (slice graphemes (inc i) n))
                 insert-text (expected before value (slice graphemes i n))]
            (when (= put-text :refused) (assign refused (inc refused)))
            (assign
              ok
              (and (= (attempt (fn [] (put s i value))) put-text)
                   (= (attempt (fn [] (put (thaw s) i value))) put-text)
                   (= (attempt (fn [] (insert (thaw s) i value))) insert-text))))
          (assign i (inc i)))))
    (check:cover 5 (> refused (* 3 n)) :refused)
    ok))

(check:assert (check:unicode 6 :min 1) writes-as-the-whole-text-does?
              :trials 150)
