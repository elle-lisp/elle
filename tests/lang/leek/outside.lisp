(elle/epoch 22)
; audited: 2026-12-12
; The clean units of leek's tests that load a heap constant: none frees the constant, and leek gives each of them no verdict.
; src/leek/plant.md
; tests/lang/overview.md

(fn []
  (def {:call-of call-of
        :closure-of closure-of
        :function function
        :identical-of identical-of
        :kind-of kind-of
        :length-of length-of
        :make-block make-block
        :native-of native-of
        :release release
        :ret ret
        :value-of value-of} ((import "./helpers")))

  (defn constant-reader [value read]
    "A function that loads the constant VALUE into the register 0, and returns
   what READ writes into the register 1. No step frees the constant."
    (function [(make-block 0
                           [(value-of 0 value)  ; 0  c, region 0, the outside's
                            read]  ; 1
                           (ret 1))]))  ; 2

  (defn constant-pair [a b]
    "A function that loads the constants A and B, and returns whether the two
   registers point to one region."
    (function [(make-block 0
                           [(value-of 0 a)  ; 0
                            (value-of 1 b)  ; 1
                            (identical-of 2 0 1)]  ; 2
                           (ret 2))]))  ; 3

  ; One host string is the constant of each load that names `text`. `twin`
  ; holds the same characters, and is another host value.
  (def text "a constant text")
  (def twin (freeze (thaw text)))

  ; Closure 0 answers the constant.
  (def loads-text (function [(make-block 0 [(value-of 0 text)] (ret 0))] :id 0))

  ; Each call of k loads the constant in a frame of its own.
  (def calls-constant
    (function [(make-block 0
                           [(closure-of 0 0 [])  ; 0  k, region 0
                            (call-of 1 0 [])  ; 1  c, region 1, the outside's
                            (call-of 2 0 [])  ; 2  the same pointer
                            (identical-of 3 1 2)  ; 3
                            (release 0)]  ; 4
                           (ret 3))]))  ; 5

  ; a holds a pointer to c, and the release of a frees a alone.
  (def borrows-constant
    (function [(make-block 0
                           [(value-of 0 text)  ; 0  c, region 0, the outside's
                            (native-of 1 "@array")  ; 1
                            (call-of 2 1 [0])  ; 2  a, region 1, holds c
                            (length-of 3 2)  ; 3
                            (release 2)  ; 4
                            (kind-of :type-of 4 0)]  ; 5  reads c
                           (ret 4))]))  ; 6
  {:borrows-constant borrows-constant
   :calls-constant calls-constant
   :constant-pair constant-pair
   :constant-reader constant-reader
   :loads-text loads-text
   :text text
   :twin twin})
