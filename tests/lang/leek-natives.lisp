(elle/epoch 22)
; audited: 2026-12-02
; Leek runs a native on copies of its arguments; its :spec says which copy goes back and what the result is, and a Move who owns what.
; src/leek/natives.md
;
; The counter-factuals: a leek that ignored a Move would see no stale read in
; `stored`, `pushed` and `head`, and would report x unreached in
; `stored-twin`, `inserted` and `grown`. A leek that moved a stored value at
; the call would give `unmoved` a stale read in place of the unreached x. A
; leek that made each fresh result own its items would see nothing in
; `frozen`, where m no longer frees x. A leek that dropped the copy it wrote
; back would answer 0 from `pushed` and 1 from `inserted`, and one that made a
; fresh region for `[:itself i]` would answer [:heap 1] from `itself`. A leek
; that read a fresh mutable result as an immutable array would stop `grown` at
; the push. A leek whose free walked every pointer would loop forever in
; `self`. A leek that knew a copy by its contents would read the two arrays of
; `equals` back as one region, and report the other unreached.

(def {:array-of array-of
      :call-of call-of
      :const-of const-of
      :expect-run expect-run
      :function function
      :leek leek
      :length-of length-of
      :make-block make-block
      :move-of move-of
      :native-of native-of
      :pair-of pair-of
      :release release
      :ret ret} ((import "./leek/helpers")))
(def {:equals equals
      :frozen-twin frozen-twin
      :grown grown
      :inserted inserted
      :itself itself
      :self self
      :stored-twin stored-twin} ((import "./leek/natives")))

; array stores x into a, and x moves into a, so the release of a frees x.
(def stored
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (native-of 1 "array")  ; 1
                          (call-of 2 1 [0])  ; 2  a, region 1, holds x
                          (move-of 0 :into 2)  ; 3  a owns x
                          (release 2)  ; 4
                          (length-of 3 0)]  ; 5  reads x
                         (ret 3))]))  ; 6
(expect-run (leek [stored]) 0
            [{:verdict :stale :at [nil 5] :reg 0 :region 0 :freed [nil 4]}]
            "a fresh result owns what moves into it")

(expect-run (leek [stored-twin]) 0 []
            "an operand read before its owner's release")

; array stores x into a, and no Move follows, so x stays with the fiber.
(def unmoved
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (native-of 1 "array")  ; 1
                          (call-of 2 1 [0])  ; 2  a, region 1, holds x
                          (release 2)  ; 3
                          (length-of 3 0)]  ; 4  reads x
                         (ret 3))]))  ; 5
(expect-run (leek [unmoved]) 0
            [{:verdict :unreached :at [nil 5] :region 0 :made [nil 0]}]
            "a call that stores a value moves nothing")

; m owns x, so %freeze's array borrows x, and m's release frees it.
(def frozen
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (array-of 1 [0])  ; 1  m, region 1
                          (move-of 0 :into 1)  ; 2  m owns x
                          (native-of 2 "%freeze")  ; 3
                          (call-of 3 2 [1])  ; 4  f, region 2, points to x
                          (release 1)  ; 5
                          (length-of 4 3)  ; 6  reads f
                          (release 3)]  ; 7
                         (ret 4))]))  ; 8
(expect-run (leek [frozen]) 1
            [{:verdict :stale :at [nil 6] :reg 3 :region 0 :freed [nil 5]}]
            "a fresh result that borrows an item of its operand")

(expect-run (leek [frozen-twin]) nil []
            "a fresh result freed before the owner of what it borrows")

; %push-array-mut stores x into m and answers m itself, and x moves into m.
(def pushed
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  m, region 0
                          (array-of 1 [])  ; 1  x, region 1
                          (native-of 2 "%push-array-mut")  ; 2
                          (call-of 3 2 [0 1])  ; 3  m holds x
                          (move-of 1 :into 0)  ; 4  m owns x
                          (length-of 4 3)  ; 5
                          (release 0)  ; 6
                          (length-of 5 1)]  ; 7  reads x
                         (ret 4))]))  ; 8
(expect-run (leek [pushed]) 1
            [{:verdict :stale :at [nil 7] :reg 1 :region 1 :freed [nil 6]}]
            "a value moved into the parameter a call stores it into")

(expect-run (leek [itself]) [:heap 0] [] "an itself result is its argument")

(expect-run (leek [equals]) 2 []
            "two arguments that hold equal values read back as two regions")

(expect-run (leek [inserted]) 2 []
            "insert's array grows and owns what moves into it")

; %first answers the head of p, which p owns.
(def head
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (const-of 1 ())  ; 1
                          (pair-of 2 0 1)  ; 2  p, region 1
                          (move-of 0 :into 2)  ; 3  p owns x
                          (native-of 3 "%first")  ; 4
                          (call-of 4 3 [2])  ; 5  y is x
                          (release 2)  ; 6
                          (length-of 5 4)]  ; 7  reads y
                         (ret 5))]))  ; 8
(expect-run (leek [head]) 0
            [{:verdict :stale :at [nil 7] :reg 4 :region 0 :freed [nil 6]}]
            "an alias result read after its owner's release")

(expect-run (leek [grown]) 2 [] "a fresh mutable result owns what moves into it")

(def dropped
  (function [(make-block 0
                         [(const-of 0 1)  ; 0
                          (native-of 1 "list")  ; 1
                          (call-of 2 1 [0])  ; 2  l, region 0
                          (const-of 3 nil)]  ; 3
                         (ret 3))]))  ; 4
(expect-run (leek [dropped]) nil
            [{:verdict :unreached :at [nil 4] :region 0 :made [nil 2]}]
            "a fresh result left unfreed, made at its call")

(expect-run (leek [self]) nil [] "a container that holds itself")

(println "leek-natives: ok")
