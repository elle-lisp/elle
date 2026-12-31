(elle/epoch 23)
; audited: 2026-12-30
; A wrapper call over two proven numbers dissolves to its %-op, and a call over
; unproven operands keeps the wrapper's guards.
;
; docs/impl/graft.md
; docs/impl/hoist.md
;
; Each wrapper is spelled two ways. `dissolved` tests both operands for numbers
; without raising, so the grafted wrapper's own guards fold away and only the op
; is left. `grafted` proves nothing, so the graft keeps the wrapper's guards.
; Which code the compiler emits is the subject here, so the test reads the
; disassembly. What each wrapper answers is a language claim, in
; tests/lang/operators.lisp.

(defn disasm-text [f]
  "The disassembly of f's bytecode, as one string."
  (string/join (fn/disasm f) " "))

; A two-operand function that proves both operands numbers, and raises nothing.
(defmacro dissolved (op)
  `(fn [a b] (if (and (number? a) (number? b)) (,op a b) :not-numbers)))

; A two-operand function that proves nothing about its operands.
(defmacro grafted (op)
  `(fn [a b] (,op a b)))

; Every guard a grafted wrapper brings raises through an Emit. `=` has no guard
; to keep, so it is not here; its number test is pinned in
; hir::typeinfer::tests::graft.
;
; The counter-factual: if a wrapper call stayed a call, its guards would live in
; the wrapper's own body, so the unproven spelling would hold no Emit either.
(def wrappers
  [[:+ (dissolved +) (grafted +)] [:- (dissolved -) (grafted -)]
   [:* (dissolved *) (grafted *)] [:< (dissolved <) (grafted <)]
   [:> (dissolved >) (grafted >)] [:<= (dissolved <=) (grafted <=)]
   [:>= (dissolved >=) (grafted >=)]])

(each [name proven unproven] wrappers
  (assert (not (string/contains? (disasm-text proven) "Emit"))
          (string name " over two proven numbers keeps no guard"))
  (assert (string/contains? (disasm-text unproven) "Emit")
          (string name " over unproven operands keeps its guards")))

; ── A dissolved wrapper leaves no capture on its caller ──

; The hoist runs before the fold, and moves every long string that stands
; outside a raise to the root of the unit. A wrapper that hands its raise's text
; to a helper leaves the caller a capture of that text after the raise is gone.
(each [name proven _] wrappers
  (assert (empty? (fn/captures proven))
          (string name " over two proven numbers captures nothing")))

(each [name f] [[:string/grapheme-at
                 (fn [s] (if (string? s) (string/grapheme-at s 0) :no-string))]
                [:string/grapheme-end
                 (fn [s] (if (string? s) (string/grapheme-end s 0) :no-string))]]
  (assert (empty? (fn/captures f))
          (string name " over a proven string captures nothing")))

; ── A counting loop over the wrappers is the loop over the intrinsics ──

; The counter is a written local no closure captures, so the graft writes it
; in place of each wrapper's parameter. Once the guards fold, the body is the
; intrinsic one, and the two functions disassemble alike.
;
; The counter-factual: a let per use would bind the counter to the wrapper's
; parameter on every iteration, and cost a store and a load the intrinsic loop
; never pays.
(defn count-ops [b]
  (if (%int? b)
    (let []
      (var i 0)
      (while (%lt i b) (assign i (%add i 1)))
      i)
    (error :b-not-int)))

(defn count-wrappers [b]
  (if (%int? b)
    (let []
      (var i 0)
      (while (< i b) (assign i (+ i 1)))
      i)
    (error :b-not-int)))

(assert (= (disasm-text count-wrappers) (disasm-text count-ops))
        "the wrapper loop disassembles to the intrinsic loop")
