(elle/epoch 22)
; audited: 2026-12-14
; Leek reads an element by an OrNil kind or its default, raises at a Destructure where the value holds none, and asks the host a Has of a leaf.
; src/leek/rules.md
;
; The counter-factuals: a leek whose RestOrNil wrote nil for its default would
; answer nil for an array, and one whose OrNil read stopped at a value of
; another shape would stop at the leaf. A leek whose ArrayMutRefOrNil took a
; mutable array alone would answer nil for the array [1 2], and one that read
; any region's items would answer 1 for a pair. A leek whose Destructure wrote
; the default would run past the array's end. A leek that gave a cell the
; default would answer nil where each of the six kinds stops. A leek whose
; OrNil read gave its element to the fiber would see nothing in `read-owned`.
; A leek whose Has swapped its operands would answer false for `text` and its
; substring, and one that handed the host a pointer would raise at both runs
; of `text-holds`, where the host asks for a string. A leek that stopped
; where the host raises would answer no :signal for a Has of an immediate.

(def {:array-of array-of
      :cell-of cell-of
      :const-of const-of
      :expect-raise expect-raise
      :expect-run expect-run
      :expect-stop expect-stop
      :function function
      :has-of has-of
      :kind-of kind-of
      :leek leek
      :length-of length-of
      :make-block make-block
      :move-of move-of
      :pair-of pair-of
      :ref-of ref-of
      :release release
      :ret ret
      :returning returning
      :stop-of stop-of
      :template-of template-of} ((import "./leek/helpers")))
(def {:template-reader template-reader} ((import "./leek/consts")))
(def {:or-nil-twin or-nil-twin :held-text text :text-holds text-holds}
  ((import "./leek/reads")))

(def both (pair 1 2))

(each [template read want what] in [[both (kind-of :first-or-nil 1 0) 1
                                     "a FirstOrNil of a pair"]
                                    [both (kind-of :rest-or-nil 1 0) 2
                                     "a RestOrNil of a pair"]
                                    [both (kind-of :first-destructure 1 0) 1
                                     "a FirstDestructure of a pair"]
                                    [both (kind-of :rest-destructure 1 0) 2
                                     "a RestDestructure of a pair"]
                                    [[1 2] (ref-of :array-mut-ref-or-nil 1 0 1)
                                     2 "an ArrayMutRefOrNil of an array"]
                                    [[1 2]
                                     (ref-of :array-mut-ref-destructure 1 0 1) 2
                                     "an ArrayMutRefDestructure of an array"]
                                    [[1 2] (ref-of :array-mut-ref-or-nil 1 0 2)
                                     nil "an ArrayMutRefOrNil past the end"]
                                    [[1 2] (kind-of :first-or-nil 1 0) nil
                                     "a FirstOrNil of an array"]
                                    [[1 2] (kind-of :rest-or-nil 1 0) ()
                                     "a RestOrNil of an array"]
                                    [text (kind-of :first-or-nil 1 0) nil
                                     "a FirstOrNil of a leaf"]
                                    [text (ref-of :array-mut-ref-or-nil 1 0 0)
                                     nil "an ArrayMutRefOrNil of a leaf"]
                                    [both (ref-of :array-mut-ref-or-nil 1 0 0)
                                     nil "an ArrayMutRefOrNil of a pair"]]
  (expect-run (leek [(template-reader template read)]) want [] what))

(each [read want what] in [[(kind-of :first-or-nil 1 0) nil
                            "a FirstOrNil of an immediate"]
                           [(kind-of :rest-or-nil 1 0) ()
                            "a RestOrNil of an immediate"]
                           [(ref-of :array-mut-ref-or-nil 1 0 0) nil
                            "an ArrayMutRefOrNil of an immediate"]]
  (expect-run (leek [(function [(make-block 0 [(const-of 0 7) read] (ret 1))])])
              want [] what))

(def mutable-ref
  (function [(make-block 0
                         [(const-of 0 7)  ; 0
                          (array-of 1 [0 0])  ; 1  m, region 0
                          (ref-of :array-mut-ref-or-nil 2 1 1)  ; 2
                          (release 1)]  ; 3
                         (ret 2))]))  ; 4
(expect-run (leek [mutable-ref]) 7 [] "an ArrayMutRefOrNil of a mutable array")

(each [template read what] in [[[1 2] (kind-of :first-destructure 1 0)
                                "a FirstDestructure of an array"]
                               [text (kind-of :rest-destructure 1 0)
                                "a RestDestructure of a leaf"]
                               [[1 2] (ref-of :array-mut-ref-destructure 1 0 2)
                                "an ArrayMutRefDestructure past the end"]
                               [both (ref-of :array-mut-ref-destructure 1 0 0)
                                "an ArrayMutRefDestructure of a pair"]]
  (expect-raise [(template-reader template read)] [nil 1] what))

(expect-raise (returning [(const-of 0 7) (kind-of :first-destructure 1 0)] 1)
              [nil 1] "a FirstDestructure of an immediate")

(each read in [(kind-of :first-or-nil 2 1) (kind-of :rest-or-nil 2 1)
               (ref-of :array-mut-ref-or-nil 2 1 0)
               (kind-of :first-destructure 2 1) (kind-of :rest-destructure 2 1)
               (ref-of :array-mut-ref-destructure 2 1 0)]
  (expect-stop (stop-of [(const-of 0 7) (cell-of 1 0) read] 2)
               :bad-operand (get read :kind) [nil 2] nil
               (string (get read :kind) " of a cell")))

; The pair p owns x, and y is x. The release of p frees x, so the read of y
; is stale.
(def read-owned
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (const-of 1 nil)  ; 1
                          (pair-of 2 0 1)  ; 2  p, region 1
                          (move-of 0 :into 2)  ; 3  p owns x
                          (kind-of :first-or-nil 3 2)  ; 4  y is x
                          (release 2)  ; 5
                          (length-of 4 3)]  ; 6  reads y
                         (ret 4))]))  ; 7
(expect-run (leek [read-owned]) 0
            [{:verdict :stale :at [nil 6] :reg 3 :region 0 :freed [nil 5]}]
            "an element read by a FirstOrNil keeps its owner")
(expect-run (leek [or-nil-twin]) 0 []
            "an element read by a FirstOrNil, used before its owner's release")

(expect-run (leek [(text-holds "c, a leaf")]) true []
            "a string holds its substring")
(expect-run (leek [(text-holds "zz, no such leaf")]) false []
            "a string holds no other string")

(each [instrs what] in [[[(const-of 0 7) (const-of 1 :k)]
                         "an :obj that is an immediate"]
                        [[(array-of 0 []) (const-of 1 :k)]
                         "an :obj that points to an array"]
                        [[(template-of 0 text) (const-of 1 :k)]
                         "a key the host refuses"]
                        [[(template-of 0 text) (array-of 1 [])]
                         "a :key that points to an array"]]
  (expect-raise (returning (concat instrs [(has-of 2 0 1)]) 2) [nil 2]
                (string "a Has of " what)))

(println "leek-reads: ok")
