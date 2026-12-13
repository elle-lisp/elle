(elle/epoch 22)
; audited: 2026-12-12
; Leek holds the struct that struct or @struct makes: a region whose items are each key and each value, read through its copy.
; src/leek/natives.md
;
; The counter-factuals: a leek that stopped at a fresh struct would run none
; of these units. A leek that held a struct as a leaf, with no item, would
; draw :unreached for x in `keyed` at the write over the register that held x.
; A leek with no copy of a struct would stop the Has of `keyed` and the call
; of `array` in `boxed` with :no-rule, and a copy that kept no item would
; answer that the struct of `keyed` lacks :k. A leek that took a struct's
; string key for the argument it came from would run past the call that
; makes it.
;
; For a mutable struct: an @struct with no :spec stops each unit with
; :no-spec, and a leek that kept no mutable struct stops it with :no-rule.
; A leek whose struct kinds took no :struct-mut would answer nil for the
; StructGetOrNil and for :j of the rest, false for the StructHasKey, and
; would raise at the StructGetDestructure. A rest that kept the source's
; shape would answer :@struct for its type. No declared native stores into
; a mutable struct, so no unit closes a cycle of mutable structs alone, and
; none shows that leek records such a copy before it fills it.

(def {:call-of call-of
      :const-of const-of
      :expect-run expect-run
      :expect-stop expect-stop
      :key-of key-of
      :kind-of kind-of
      :leek leek
      :native-of native-of
      :run-of run-of
      :stop-of stop-of
      :template-of template-of} ((import "./leek/helpers")))
(def {:boxed boxed :keyed keyed :read-by read-by :rested rested}
  ((import "./leek/structs")))

(expect-run (leek [(keyed :k)]) true []
            "a struct holds the key it was made with")
(expect-run (leek [(keyed :j)]) false [] "a struct lacks any other key")

(expect-run (leek [boxed]) true []
            "a struct read back out of an array is itself")

; struct copies a heap string key into its own value, so the struct holds a second
; heap value.
(expect-stop (stop-of [(template-of 0 "a long key")  ; 0  region 0
                       (const-of 1 7)  ; 1
                       (native-of 2 "struct")  ; 2
                       (call-of 3 2 [0 1])] 3)  ; 3
             :no-rule :call [nil 3] "struct" "a struct of a string key")

(expect-run (run-of [(keyed :k "@struct")]) true []
            "a mutable struct holds the key it was made with")
(expect-run (run-of [(keyed :j "@struct")]) false []
            "a mutable struct lacks any other key")

(expect-run (run-of [(read-by :struct-get-or-nil)]) 7 []
            "a StructGetOrNil reads a mutable struct")
(expect-run (run-of [(read-by :struct-get-destructure)]) 7 []
            "a StructGetDestructure reads a mutable struct")
(expect-run (run-of [(read-by :struct-has-key)]) true []
            "a StructHasKey reads a mutable struct")

(expect-run (run-of [(rested (fn [r] (key-of :struct-get-or-nil 7 r :j)))]) 8 []
            "the rest of a mutable struct keeps each other key")
(expect-run (run-of [(rested (fn [r] (kind-of :type-of 7 r)))]) :struct []
            "the rest of a mutable struct is a struct")

; @struct copies a string key into its own value, as struct does.
(expect-stop (stop-of [(template-of 0 "a long key")  ; 0  region 0
                       (const-of 1 7)  ; 1
                       (native-of 2 "@struct")  ; 2
                       (call-of 3 2 [0 1])] 3)  ; 3
             :no-rule :call [nil 3] "@struct" "a mutable struct of a string key")

(println "leek-structs: ok")
