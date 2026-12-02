(elle/epoch 22)
; audited: 2026-12-02
; Leek hands a native a deep copy of each argument: one copy for each region, a cycle that ends, and a stop at a closure or a cell at any depth.
; src/leek/overview.md
;
; The counter-factuals: a leek that copied one level would hand `%first` each
; of the three pairs that reach a closure or a cell, and answer 7. A leek that
; filled the copy of a mutable array before it recorded that copy would never
; end in `cyclic`. A leek that copied a region once for each path to it would
; not know the first copy of x in the frozen array of `two-paths`, and would
; stop. A leek that refused a freed region would stop in `freed-inside`, where
; the read has given the verdict.

(def {:array-of array-of
      :call-of call-of
      :cell-of cell-of
      :closure-of closure-of
      :const-of const-of
      :expect-run expect-run
      :expect-stop expect-stop
      :function function
      :kind-of kind-of
      :leek leek
      :make-block make-block
      :native-of native-of
      :pair-of pair-of
      :refusal-of refusal-of
      :release release
      :ret ret} ((import "./leek/helpers")))
(def {:cyclic cyclic :two-paths two-paths} ((import "./leek/deep")))

; Function 0 answers 1.
(def inner (function [(make-block 0 [(const-of 0 1)] (ret 0))] :id 0))

(defn stop-in [instrs]
  "The error leek raises at the last of INSTRS, a call of `%first` into the
   register 9, in a unit that holds the function 0."
  (refusal-of (fn [] (leek [(function [(make-block 0 instrs (ret 9))]) inner]))))

(defn first-of [made]
  "The instructions MADE, which leave a pointer in the register 0, then a
   pair of 7 and that pointer, and a call of `%first` on the pair."
  (concat made
          [(const-of 1 7)  ; the head
           (pair-of 2 1 0)  ; p holds the pointer
           (native-of 3 "%first") (call-of 9 3 [2])]))

(each [made what] in [[[(closure-of 0 0 [])] "a closure"]
                      [[(const-of 5 1) (cell-of 0 5)] "a cell"]]
  (let [instrs (first-of made)]
    (expect-stop (stop-in instrs) :no-rule :call [nil (- (length instrs) 1)]
                 "%first" (string "a native handed a pair that holds " what))))

(expect-stop (stop-in [(closure-of 0 0 [])  ; 0  k, region 0
                       (const-of 1 7)  ; 1
                       (pair-of 2 1 0)  ; 2  p, region 1, holds k
                       (pair-of 4 1 2)  ; 3  q, region 2, holds p
                       (native-of 3 "%first")  ; 4
                       (call-of 9 3 [4])])  ; 5
             :no-rule :call [nil 5] "%first"
             "a native handed a pair two levels above a closure")

(expect-run (leek [two-paths]) 2 [] "two paths to one region reach one copy")

; The release frees x while m still points to it. The Freeze reads m, which
; draws the verdict, and the call runs on the items as they stand.
(def freed-inside
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (array-of 1 [0])  ; 1  m, region 1, holds x
                          (release 0)  ; 2
                          (kind-of :freeze 2 1)  ; 3  f, region 2
                          (const-of 3 7)  ; 4
                          (release 2)  ; 5
                          (release 1)]  ; 6
                         (ret 3))]))  ; 7
(def ran (leek [freed-inside]))
(expect-run ran 7
            [{:verdict :stale :at [nil 3] :reg 1 :region 0 :freed [nil 2]}]
            "a native handed an array that holds a freed region")
(assert (= {:made [nil 3] :freed [nil 5]} (get (get ran :regions) 2))
        "the call ran, and made its result")

; Last, because a leek that never ends here runs no case after it.
(expect-run (leek [cyclic]) 2 [] "the copy of a region that holds itself")

(println "leek-deep: ok")
