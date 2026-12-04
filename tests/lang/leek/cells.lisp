(elle/epoch 22)
; audited: 2026-12-02
; The clean units of leek's tests that hold a cell: leek gives each of them no verdict.
; src/leek/plant.md
; tests/lang/overview.md

(fn []
  (def {:array-of array-of
        :call-of call-of
        :capture-of capture-of
        :cell-of cell-of
        :closure-of closure-of
        :const-of const-of
        :function function
        :length-of length-of
        :load-of load-of
        :make-block make-block
        :move-of move-of
        :param-of param-of
        :release release
        :ret ret
        :store-of store-of} ((import "./helpers")))

  (def loads
    (function [(make-block 0
                           [(const-of 0 7)  ; 0
                            (cell-of 1 0)  ; 1  c, region 0
                            (load-of 2 1)  ; 2
                            (release 1)]  ; 3
                           (ret 2))]))  ; 4

  (def stores
    (function [(make-block 0
                           [(const-of 0 7)  ; 0
                            (cell-of 1 0)  ; 1  c, region 0
                            (const-of 2 8)  ; 2
                            (store-of 1 2)  ; 3
                            (load-of 3 1)  ; 4
                            (release 1)]  ; 5
                           (ret 3))]))  ; 6

  ; c borrows x, so the release of c leaves x to a release of its own.
  (def cell-borrows
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  x, region 0
                            (cell-of 1 0)  ; 1  c, region 1
                            (release 1)  ; 2
                            (length-of 2 0)  ; 3  reads x
                            (release 0)]  ; 4
                           (ret 2))]))  ; 5

  (def cell-owns-twin
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  x, region 0
                            (cell-of 1 0)  ; 1  c, region 1
                            (move-of 0 :into 1)  ; 2  c owns x
                            (load-of 2 1)  ; 3  y is x
                            (length-of 3 2)  ; 4  reads y
                            (release 1)]  ; 5
                           (ret 3))]))  ; 6

  ; c owns x. A load reads x out before the store writes y over it. Then x
  ; moves to the fiber, which frees it, and y moves into c.
  (def swapped
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  x, region 0
                            (cell-of 1 0)  ; 1  c, region 1
                            (move-of 0 :into 1)  ; 2  c owns x
                            (const-of 0 nil)  ; 3  the register lets go of x
                            (array-of 2 [])  ; 4  y, region 2
                            (load-of 3 1)  ; 5  old is x
                            (store-of 1 2)  ; 6  c holds y
                            (move-of 2 :into 1)  ; 7  c owns y
                            (move-of 3)  ; 8  the fiber owns x
                            (length-of 4 3)  ; 9  reads old
                            (release 3)  ; 10  frees x
                            (release 1)]  ; 11  frees c and y
                           (ret 4))]))  ; 12

  ; Closure 0 stores its argument into the cell it captures.
  (def sets
    (function [(make-block 0
                           [(param-of 0 0)  ; 0
                            (capture-of 1 0)  ; 1  c
                            (store-of 1 0)  ; 2
                            (const-of 2 nil)]  ; 3
                           (ret 2))]  ; 4
              :id 0 :params 1 :captures ['c]))

  ; The entry function and k hold one cell, so the load reads what k stored.
  (def shares
    (function [(make-block 0
                           [(const-of 0 7)  ; 0
                            (cell-of 1 0)  ; 1  c, region 0
                            (closure-of 2 0 [1])  ; 2  k, region 1
                            (const-of 3 8)  ; 3
                            (call-of 4 2 [3])  ; 4
                            (load-of 5 1)  ; 5
                            (release 2)  ; 6
                            (release 1)]  ; 7
                           (ret 5))]))  ; 8
  {:cell-borrows cell-borrows
   :cell-owns-twin cell-owns-twin
   :loads loads
   :sets sets
   :shares shares
   :stores stores
   :swapped swapped})
