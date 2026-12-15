(elle/epoch 22)
; audited: 2026-12-12
; The clean units of leek's tests that make a region from a constant's template: leek gives each of them no verdict.
; src/leek/plant.md
; tests/lang/overview.md

(fn []
  (def {:call-of call-of
        :const-of const-of
        :function function
        :kind-of kind-of
        :length-of length-of
        :make-block make-block
        :move-of move-of
        :native-of native-of
        :part-of part-of
        :release release
        :ret ret
        :template-of template-of} ((import "./helpers")))

  (defn template-reader [template read]
    "A function that makes a region from TEMPLATE into the register 0, and
   returns what READ writes into the register 1."
    (function [(make-block 0
                           [(template-of 0 template)  ; 0  region 0
                            read  ; 1
                            (release 0)]  ; 2
                           (ret 1))]))  ; 3

  ; One host string is the template of two steps, so only a copy for each
  ; region tells s from t once a native hands both back.
  (def abc "abc, a leaf of text")
  (def leaf-equals
    (function [(make-block 0
                           [(template-of 0 abc)  ; 0  s, region 0
                            (template-of 1 abc)  ; 1  t, region 1
                            (native-of 2 "@array")  ; 2
                            (call-of 3 2 [0 1])  ; 3  a, region 2, holds s and t
                            (move-of 0 :into 3)  ; 4  a owns s
                            (move-of 1 :into 3)  ; 5  a owns t
                            (const-of 0 nil)  ; 6  the register lets go of s
                            (const-of 1 nil)  ; 7  the register lets go of t
                            (length-of 4 3)  ; 8
                            (release 3)]  ; 9
                           (ret 4))]))  ; 10

  ; %pair takes the leaf s, and its pair holds the pointer to s.
  (def leaf-paired
    (function [(make-block 0
                           [(template-of 0 abc)  ; 0  s, region 0
                            (const-of 1 nil)  ; 1
                            (native-of 2 "%pair")  ; 2
                            (call-of 3 2 [0 1])  ; 3  p, region 1
                            (part-of :first 4 3)  ; 4  y is s
                            (kind-of :type-of 5 4)  ; 5
                            (release 3)  ; 6
                            (release 0)]  ; 7
                           (ret 5))]))  ; 8
  {:leaf-equals leaf-equals
   :leaf-paired leaf-paired
   :template-reader template-reader})
