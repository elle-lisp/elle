(elle/epoch 22)
; audited: 2026-12-14
; Leek holds the set and the leaf a native makes, hands a native a copy of a leaf, and stops at a leaf over an argument.
; src/leek/natives.md
;
; The counter-factuals: a leek that stopped at a fresh set, string or bytes
; would run none of the clean units here, and a set, string or bytes with no
; :spec stops each with :no-spec. A leek that held a set as a leaf, with no
; item, would draw :unreached for x in `set-holds` where the register lets go
; of x, and would run the set of a mutable array. One with no copy of a set,
; or of a mutable set, would stop the Has of either with :no-rule. A leek with
; no witness of a set would stop each type kind of `set-made` with
; :bad-operand. A bytes that answered bytes handed to it would draw :bad-spec
; at the second call of `byted`. A leek that read no :embeds would run
; `(string b)` over the bytes b, and one that stopped at a region at any
; argument would stop `string-borrows`. A leek that handed a native the leaf
; itself would see no change in the @string that %string-push-mut writes
; into, and a leek that wrote no leaf back would answer false for the stored
; push.

(def {:array-of array-of
      :call-of call-of
      :const-of const-of
      :expect-run expect-run
      :expect-stop expect-stop
      :has-of has-of
      :kind-of kind-of
      :native-of native-of
      :op-of op-of
      :release release
      :returning returning
      :run-of run-of
      :stop-of stop-of
      :template-of template-of} ((import "./leek/helpers")))
(def {:byted byted
      :set-holds set-holds
      :set-made set-made
      :string-borrows string-borrows
      :stringed stringed} ((import "./leek/shapes")))

(def natives (compile/primitives))
(def leek-over (import "../../src/leek/leek"))

(defn spec-of [params result &named rest mutable]
  "A :spec of the modes PARAMS and the kind RESULT, with the mode REST of
   each further argument, and a fresh result that is MUTABLE or not."
  {:params params :rest rest :result result :mutable (= true mutable)})

(defn lying [specs]
  "A leek that reads the :spec SPECS gives a native's name, and the :spec
   each other native declares."
  (get (leek-over (->array (map (fn [e]
                                  (def spec (get specs (get e :name)))
                                  (if (nil? spec) e (put e :spec spec))) natives)))
       :leek))

(defn told [run unit]
  "What the leek RUN answers for UNIT, or the error it raises."
  (def [_ answer] (protect (run unit)))
  answer)

(def made-mutable (spec-of [] :fresh :rest [:stored :result] :mutable true))

(expect-run (run-of [(set-made :type-of)]) :set [] "a set's type")
(expect-run (run-of [(set-made :is-set)]) true [] "a set is a set")
(expect-run (run-of [(set-made :is-set-mut)]) false [] "a set is no mutable set")
(expect-run (run-of [(set-made :array-mut-len)]) 0 [] "a set is no array")
(expect-run (run-of [set-holds]) true []
            "a set holds the string it was made with")

(def set-mut-leek (lying {"@set" made-mutable}))
(expect-run (told set-mut-leek [(set-made :type-of "@set")]) :@set []
            "a mutable set's type")
(expect-run (told set-mut-leek [(set-made :is-set-mut "@set")]) true []
            "a mutable set is a mutable set")
(expect-run (told set-mut-leek
                  (returning [(const-of 0 1)  ; 0
                              (native-of 1 "@set")  ; 1
                              (call-of 2 1 [0])  ; 2  s, region 0
                              (has-of 3 2 0)  ; 3
                              (release 2)] 3))  ; 4
            true [] "a mutable set holds what it was made with")

; set copies a mutable element into an immutable one, so the set holds a
; second heap value.
(expect-stop (stop-of [(array-of 0 [])  ; 0  region 0
                       (native-of 1 "set")  ; 1
                       (call-of 2 1 [0])] 2)  ; 2
             :no-rule :call [nil 2] "set" "a set of a mutable array")

(expect-run (run-of [stringed]) true [] "a string of two immediates")
(expect-run (run-of [string-borrows]) true []
            "a string of a string at an argument string embeds none of")
(expect-run (run-of [byted]) true [] "bytes of bytes are new bytes")

; string decodes immutable bytes in place, so its leaf would lie over b.
(expect-stop (stop-of [(const-of 0 97)  ; 0
                       (native-of 1 "bytes")  ; 1
                       (call-of 2 1 [0])  ; 2  b, region 0
                       (native-of 3 "string")  ; 3
                       (call-of 4 3 [2])] 4)  ; 4
             :no-rule :call [nil 4] "string" "a string over bytes")

(expect-run (told (lying {"@string" made-mutable})
                  (returning [(template-of 0 "a, a leaf of text")  ; 0  region 0
                              (native-of 1 "@string")  ; 1
                              (call-of 2 1 [0])  ; 2  s, region 1
                              (kind-of :type-of 3 2)  ; 3
                              (release 2)  ; 4
                              (release 0)] 3))  ; 5
            :@string [] "a mutable string is a leaf")

(expect-stop (told (lying {"box" (spec-of [:borrowed] :fresh :mutable true)})
                   (returning [(const-of 0 1)  ; 0
                               (native-of 1 "box")  ; 1
                               (call-of 2 1 [0])] 2))  ; 2
             :no-rule :call [nil 2] "box" "a box is no shape leek holds")

(def pushed-onto "a, a leaf of text")
(def pushed-text "c, a leaf of text")

(defn pushed [mode]
  "A leek over a unit that pushes `pushed-text` onto the mutable string s of
   `pushed-onto`, under a :spec of %string-push-mut whose second parameter
   has the mode MODE, and returns whether s then equals the two joined."
  (told (lying {"@string" made-mutable
                "%string-push-mut" (spec-of [:returned mode] [:itself 0])})
        (returning [(template-of 0 pushed-onto)  ; 0  region 0
                    (native-of 1 "@string")  ; 1
                    (call-of 2 1 [0])  ; 2  s, region 1
                    (template-of 3 pushed-text)  ; 3  region 2
                    (native-of 4 "%string-push-mut")  ; 4
                    (call-of 5 4 [2 3])  ; 5
                    (template-of 6 (string pushed-onto pushed-text))  ; 6  region 3
                    (op-of :compare 7 :eq 2 6)  ; 7
                    (release 0)  ; 8
                    (release 2)  ; 9
                    (release 3)  ; 10
                    (release 6)] 7)))  ; 11

(expect-stop (pushed :borrowed) :bad-spec :call [nil 5] "%string-push-mut"
             "a native that writes into a leaf it borrows")
(expect-run (pushed [:stored [:param 0]]) true []
            "a leaf stored into holds what the native wrote")

(println "leek-shapes: ok")
