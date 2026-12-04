(elle/epoch 22)
; audited: 2026-12-02
; The clean units of leek's tests that make a struct: leek gives each of them no verdict.
; src/leek/plant.md
; tests/lang/overview.md

(fn []
  (def {:array-of array-of
        :call-of call-of
        :const-of const-of
        :function function
        :has-of has-of
        :identical-of identical-of
        :key-of key-of
        :make-block make-block
        :move-of move-of
        :native-of native-of
        :ref-of ref-of
        :release release
        :rest-of rest-of
        :ret ret} ((import "./helpers")))

  (defn keyed [key &opt maker]
    "A function that makes a struct of :k and x by the native MAKER, struct
   where the call names none, and returns whether the struct holds KEY. s owns
   x once x moves there, and the register lets go of x, so s alone reaches x
   until the release of s frees both."
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  x, region 0
                            (const-of 1 :k)  ; 1
                            (native-of 2 (or maker "struct"))  ; 2
                            (call-of 3 2 [1 0])  ; 3  s, region 1, holds :k and x
                            (move-of 0 :into 3)  ; 4  s owns x
                            (const-of 0 nil)  ; 5  the register lets go of x
                            (const-of 4 key)  ; 6
                            (has-of 5 3 4)  ; 7
                            (release 3)]  ; 8  frees s and x
                           (ret 5))]))  ; 9

  ; array takes the struct s, and its array holds the pointer to s.
  (def boxed
    (function [(make-block 0
                           [(const-of 0 :k)  ; 0
                            (const-of 1 7)  ; 1
                            (native-of 2 "struct")  ; 2
                            (call-of 3 2 [0 1])  ; 3  s, region 0
                            (native-of 4 "array")  ; 4
                            (call-of 5 4 [3])  ; 5  a, region 1, holds s
                            (ref-of :array-mut-ref-or-nil 6 5 0)  ; 6  t is s
                            (identical-of 7 6 3)  ; 7
                            (release 5)  ; 8
                            (release 3)]  ; 9
                           (ret 7))]))  ; 10

  (defn read-by [kind]
    "A function that makes the mutable struct m of :k and 7, and returns what
   the kind KIND reads of :k in m."
    (function [(make-block 0
                           [(const-of 0 :k)  ; 0
                            (const-of 1 7)  ; 1
                            (native-of 2 "@struct")  ; 2
                            (call-of 3 2 [0 1])  ; 3  m, region 0
                            (key-of kind 4 3 :k)  ; 4
                            (release 3)]  ; 5
                           (ret 4))]))  ; 6

  (defn rested [read]
    "A function that makes the mutable struct m of :k and 7 and of :j and 8,
   then r, the rest of m without :k, and returns what READ, a function of a
   register, reads of r into the register 7."
    (function [(make-block 0
                           [(const-of 0 :k)  ; 0
                            (const-of 1 7)  ; 1
                            (const-of 2 :j)  ; 2
                            (const-of 3 8)  ; 3
                            (native-of 4 "@struct")  ; 4
                            (call-of 5 4 [0 1 2 3])  ; 5  m, region 0
                            (rest-of 6 5 [:k])  ; 6  r, region 1
                            (read 6)  ; 7
                            (release 6)  ; 8
                            (release 5)]  ; 9
                           (ret 7))]))  ; 10
  {:boxed boxed :keyed keyed :read-by read-by :rested rested})
