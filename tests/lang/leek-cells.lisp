(elle/epoch 22)
; audited: 2026-12-02
; Leek makes a cell that borrows its one value, reads and writes that value, and sweeps where a store takes a pointer out.
; src/leek/overview.md
;
; The counter-factuals: a leek whose LoadCaptureCell answered its cell would
; return [:heap 0] from `loads`, and one whose StoreCaptureCell wrote nothing
; would return 7 from `stores`. A leek that copied a cell into each closure
; would return 7 from `shares`. A leek whose MakeCaptureCell made the cell own
; its value would draw :stale in `cell-borrows`, and one that refused a Move
; into a cell would stop `cell-owns`. A leek whose store gave the old value to
; the fiber would see nothing in `kept`, and one whose store moved the new
; value into the cell would stop `swapped` at the Move of y. A leek that swept
; after a write over a register alone would see nothing in `overwritten`,
; where the cell's release frees x. A leek whose MakeCaptureCell or
; StoreCaptureCell read no register would see nothing in `made-stale` and
; `stored-stale`. A leek that read any region as a cell would return 7 from
; the load of an array, and would run past the store into one. A leek that
; read a cell as an array would answer 1 for its Length, and one that copied
; a cell for a native would raise the host's match error at `array`.

(def {:array-of array-of
      :call-of call-of
      :cell-of cell-of
      :const-of const-of
      :expect-run expect-run
      :expect-stop expect-stop
      :function function
      :leek leek
      :length-of length-of
      :load-of load-of
      :make-block make-block
      :move-of move-of
      :native-of native-of
      :release release
      :ret ret
      :stop-of stop-of
      :store-of store-of} ((import "./leek/helpers")))
(def {:cell-borrows cell-borrows
      :cell-owns-twin cell-owns-twin
      :loads loads
      :sets sets
      :shares shares
      :stores stores
      :swapped swapped} ((import "./leek/cells")))

(expect-run (leek [loads]) 7 []
            "a LoadCaptureCell reads the value its cell holds")
(expect-run (leek [stores]) 8 []
            "a StoreCaptureCell writes over the cell's value")
(expect-run (leek [shares sets]) 8 [] "a closure and its maker hold one cell")

(expect-run (leek [cell-borrows]) 0 [] "a cell borrows its value")

; x moves into c, so the release of c frees x, and the read of y is stale.
(def cell-owns
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (cell-of 1 0)  ; 1  c, region 1
                          (move-of 0 :into 1)  ; 2  c owns x
                          (load-of 2 1)  ; 3  y is x
                          (release 1)  ; 4
                          (length-of 3 2)]  ; 5  reads y
                         (ret 3))]))  ; 6
(expect-run (leek [cell-owns]) 0
            [{:verdict :stale :at [nil 5] :reg 2 :region 0 :freed [nil 4]}]
            "a value read out of a cell, used after the cell's release")

(expect-run (leek [cell-owns-twin]) 0 []
            "a value read out of a cell, used before the cell's release")

; c owns x, and the store leaves x with c. The release of old frees x, and
; the release of c frees it again.
(def kept
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (cell-of 1 0)  ; 1  c, region 1
                          (move-of 0 :into 1)  ; 2  c owns x
                          (const-of 2 nil)  ; 3
                          (load-of 3 1)  ; 4  old is x
                          (store-of 1 2)  ; 5  c holds nil, and still owns x
                          (release 3)  ; 6  frees x
                          (release 1)]  ; 7  frees c, and x again
                         (ret 2))]))  ; 8
(expect-run (leek [kept]) nil
            [{:verdict :twice :at [nil 7] :region 0 :freed [nil 6]}]
            "an overwritten value keeps its owner until a Move")

(expect-run (leek [swapped]) 0 []
            "an old value moved to the fiber, and a new one into the cell")

; c owns x, and nil is stored over x while no register holds x. Nothing
; reaches x from the store on, and the release of c frees it late.
(def overwritten
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (cell-of 1 0)  ; 1  c, region 1
                          (move-of 0 :into 1)  ; 2  c owns x
                          (const-of 0 nil)  ; 3  the register lets go of x
                          (store-of 1 0)  ; 4  c holds nil
                          (release 1)]  ; 5  frees c and x
                         (ret 0))]))  ; 6
(expect-run (leek [overwritten]) nil
            [{:verdict :unreached :at [nil 4] :region 0 :made [nil 0]}]
            "a value stored over while its cell alone reaches it")

(def made-stale
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (release 0)  ; 1
                          (cell-of 1 0)  ; 2  reads x; c, region 1
                          (release 1)  ; 3
                          (const-of 2 nil)]  ; 4
                         (ret 2))]))  ; 5
(expect-run (leek [made-stale]) nil
            [{:verdict :stale :at [nil 2] :reg 0 :region 0 :freed [nil 1]}]
            "a MakeCaptureCell uses its value")

(def stored-stale
  (function [(make-block 0
                         [(const-of 0 nil)  ; 0
                          (cell-of 1 0)  ; 1  c, region 0
                          (array-of 2 [])  ; 2  x, region 1
                          (release 2)  ; 3
                          (release 1)  ; 4
                          (store-of 1 2)]  ; 5  reads c, then x
                         (ret 0))]))  ; 6
(expect-run (leek [stored-stale]) nil
            [{:verdict :stale :at [nil 5] :reg 1 :region 0 :freed [nil 4]}
             {:verdict :stale :at [nil 5] :reg 2 :region 1 :freed [nil 3]}]
            "a StoreCaptureCell uses its cell, then its value")

(expect-stop (stop-of [(const-of 0 7) (load-of 1 0)] 1) :bad-operand
             :load-capture-cell [nil 1] nil "a LoadCaptureCell of an immediate")

(expect-stop (stop-of [(const-of 0 7) (array-of 1 [0]) (load-of 2 1)] 2)
             :bad-operand :load-capture-cell [nil 2] nil
             "a LoadCaptureCell of an array")

(expect-stop (stop-of [(const-of 0 7) (array-of 1 [0]) (store-of 1 0)] 0)
             :bad-operand :store-capture-cell [nil 2] nil
             "a StoreCaptureCell into an array")

(expect-stop (stop-of [(const-of 0 7) (cell-of 1 0) (length-of 2 1)] 2)
             :bad-operand :length [nil 2] nil "a Length of a cell")

(expect-stop (stop-of [(const-of 0 7)  ; 0
                       (cell-of 1 0)  ; 1
                       (native-of 2 "array")  ; 2
                       (call-of 3 2 [1])] 3)  ; 3
             :no-rule :call [nil 3] "array" "a native handed a cell")

(println "leek-cells: ok")
