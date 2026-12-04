(elle/epoch 22)
; audited: 2026-12-02
; Leek reads a struct by its keys: the value of a key, whether the struct holds it, and the rest without some keys.
; src/leek/rules.md
;
; The counter-factuals: a leek with no rule for a kind of a struct stops each
; unit here with :no-rule. A read that looked for the key among the values
; too would answer :k from `by-key`. A rest whose region owned what it keeps
; would draw :stale at the last read of `rests`, and one that kept an excluded
; key would answer true for `rest-holds :j`. A StructHasKey that asked for a
; value other than nil would answer false for `rest-holds :k`. A leek that read
; a leaf as no struct would answer nil for `error-key :kind`. One that wrote a
; leaf's heap value would run past the read of :message, and one that read a
; cell as no struct would run past each read of a cell. A leek that took any
; key would run past each key that is no keyword or symbol.

(def {:array-of array-of
      :call-of call-of
      :cell-of cell-of
      :const-of const-of
      :expect-raise expect-raise
      :expect-run expect-run
      :expect-stop expect-stop
      :key-of key-of
      :kind-of kind-of
      :leek leek
      :native-of native-of
      :refusal-of refusal-of
      :rest-of rest-of
      :returning returning
      :run-of run-of
      :stop-of stop-of} ((import "./leek/helpers")))
(def {:by-key by-key
      :error-key error-key
      :error-rest error-rest
      :gets gets
      :on-array on-array
      :on-seven on-seven
      :rest-holds rest-holds
      :rests rests
      :rests-nothing rests-nothing} ((import "./leek/entries")))
(def {:pushes-frozen pushes-frozen} ((import "./leek/fibers")))

(expect-run (run-of [(gets :struct-get-or-nil :k)]) true []
            "a StructGetOrNil writes the value of its key")
(expect-run (run-of [(gets :struct-get-or-nil :j)]) false []
            "a StructGetOrNil writes nil for a key its struct lacks")
(expect-run (run-of [(gets :struct-get-destructure :k)]) true []
            "a StructGetDestructure writes the value of its key")
(expect-run (run-of [by-key]) 7 [] "a key is never a value of the struct")

(expect-raise (returning [(const-of 0 :k)  ; 0
                          (const-of 1 7)  ; 1
                          (native-of 2 "struct")  ; 2
                          (call-of 3 2 [0 1])  ; 3  s, region 0
                          (key-of :struct-get-destructure 4 3 :j)] 4)  ; 4
              [nil 4] "a StructGetDestructure of a key its struct lacks raises")
(expect-raise (on-seven [(key-of :struct-get-destructure 1 0 :k)] 1) [nil 1]
              "a StructGetDestructure of an immediate raises")
(expect-raise (returning [(array-of 0 [])
                          (key-of :struct-get-destructure 1 0 :k)] 1) [nil 1]
              "a StructGetDestructure of an array raises")

(expect-run (run-of (on-seven [(key-of :struct-get-or-nil 1 0 :k)
                               (kind-of :is-nil 2 1)] 2)) true []
            "a StructGetOrNil of an immediate writes nil")
(expect-run (run-of [(on-array [(key-of :struct-get-or-nil 1 0 :k)
                                (kind-of :is-nil 2 1)] 2)]) true []
            "a StructGetOrNil of an array writes nil")
(expect-run (run-of (on-seven [(key-of :struct-has-key 1 0 :k)] 1)) false []
            "a StructHasKey of an immediate writes false")
(expect-run (run-of [(on-array [(key-of :struct-has-key 1 0 :k)] 1)]) false []
            "a StructHasKey of an array writes false")

(expect-run (run-of [rests]) true []
            "a StructRest keeps each pointer, and owns nothing")
(expect-run (run-of [(rest-holds :k)]) true []
            "a rest holds a key it keeps, though its value is nil")
(expect-run (run-of [(rest-holds :j)]) false []
            "a rest lacks each key it excludes")
(expect-run (run-of [rests-nothing]) :struct []
            "the rest of an immediate is a struct")

(expect-run (run-of (error-key :struct-get-or-nil :kind)) :pop []
            "a StructGetOrNil reads the error value of a raise")
(expect-run (run-of (error-key :struct-has-key :error)) true []
            "a StructHasKey reads the error value of a raise")
(expect-run (run-of (error-key :struct-get-or-nil :error :over pushes-frozen))
            :type-error [] "a StructGetOrNil reads the host's error value")
(expect-run (run-of (error-key :struct-has-key :message :over pushes-frozen))
            true [] "a StructHasKey reads a key whose value is a heap value")
(expect-run (run-of (error-rest [:error] :kind)) :pop []
            "a StructRest of the error value of a raise")
(expect-run (run-of (error-rest [:message] :error :over pushes-frozen))
            :type-error [] "a StructRest that excludes a leaf's heap value")

; The host's error value holds its :message as a string, which no region holds.
(expect-stop (refusal-of (fn []
                           (leek (error-key :struct-get-or-nil :message
                                   :over pushes-frozen)))) :no-rule
             :struct-get-or-nil [nil 7] nil
             "a StructGetOrNil of a leaf's heap value")
(expect-stop (refusal-of (fn []
                           (leek (error-key :struct-get-destructure :message
                                   :over pushes-frozen)))) :no-rule
             :struct-get-destructure [nil 7] nil
             "a StructGetDestructure of a leaf's heap value")
(expect-stop (refusal-of (fn []
                           (leek (error-rest [:error] :error :over pushes-frozen))))
             :no-rule :struct-rest [nil 7] nil
             "a StructRest that keeps a leaf's heap value")

(each [instr what] in [[(key-of :struct-get-or-nil 2 1 :k) "a StructGetOrNil"]
                       [(key-of :struct-get-destructure 2 1 :k)
                        "a StructGetDestructure"]
                       [(key-of :struct-has-key 2 1 :k) "a StructHasKey"]
                       [(rest-of 2 1 []) "a StructRest"]]
  (expect-stop (stop-of [(const-of 0 7) (cell-of 1 0) instr] 2)
               :bad-operand (get instr :kind) [nil 2] nil
               (string what " of a cell")))

(each [instr what] in [[(key-of :struct-get-or-nil 1 0 "k") "a string :key"]
                       [(key-of :struct-get-destructure 1 0 nil) "a nil :key"]
                       [(key-of :struct-has-key 1 0 1) "an integer :key"]
                       [(rest-of 1 0 ["k"]) "a string in :exclude-keys"]
                       [(rest-of 1 0 :k) "an :exclude-keys of a keyword"]]
  (expect-stop (stop-of [(const-of 0 7) instr] 1) :bad-operand (get instr :kind)
               [nil 1] nil what))

(println "leek-entries: ok")
