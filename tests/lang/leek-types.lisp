(elle/epoch 22)
; audited: 2026-12-02
; Leek answers a TypeOf, each type check and an ArrayMutLen for an immediate as the host does, and for a pointer by its region's shape.
; src/leek/rules.md
;
; The counter-factuals: a leek that handed the host a pointer would answer
; :array for the type of every region, and true for the IsArray of each. A
; leek that ran the host's `array?` for IsArray would answer true for a
; mutable array, and one that ran its `empty?` for IsEmpty would raise at an
; integer. A leek that counted the items of any region would answer 2 for the
; ArrayMutLen of a pair, and one that took a mutable array alone would answer
; 0 for an array. A leek that read a cell as a host value would answer a type
; for it, and 0 for its ArrayMutLen. A leek with no witness of a struct would
; stop its TypeOf with :bad-operand, and one with no witness of a mutable
; struct would stop each kind of the :struct-mut sample with :bad-operand.

(def {:array-of array-of
      :call-of call-of
      :cell-of cell-of
      :closure-of closure-of
      :const-of const-of
      :expect-stop expect-stop
      :function function
      :kind-of kind-of
      :make-block make-block
      :native-of native-of
      :pair-of pair-of
      :release release
      :ret ret
      :run-of run-of
      :stop-of stop-of} ((import "./leek/helpers")))

; A sample is its name, the instructions that leave its value in the register
; 5, and whether a Release of that register follows the read.
(def samples
  [[:nil [(const-of 5 nil)] false] [:empty [(const-of 5 ())] false]
   [:bool [(const-of 5 false)] false] [:int [(const-of 5 7)] false]
   [:float [(const-of 5 1.5)] false] [:keyword [(const-of 5 :k)] false]
   [:symbol [(const-of 5 'k)] false] [:native [(native-of 5 "array")] false]
   [:array-mut [(const-of 0 7) (array-of 5 [0 0])] true]
   [:array [(const-of 0 7) (native-of 1 "array") (call-of 5 1 [0 0])] true]
   [:pair [(const-of 0 7) (const-of 1 ()) (pair-of 5 0 1)] true]
   [:closure [(closure-of 5 0 [])] true]
   [:struct [(const-of 0 :k) (native-of 1 "struct") (call-of 5 1 [0 0])] true]
   [:struct-mut [(const-of 0 :k) (native-of 1 "@struct") (call-of 5 1 [0 0])]
    true]])

(def k (function [(make-block 0 [(const-of 0 nil)] (ret 0))] :id 0))

(defn answer-of [kind sample]
  "What leek returns for KIND of the value of SAMPLE, which has to draw no
   verdict. A run that stops returns nil, and fails the assertion."
  (def [name instrs frees?] sample)
  (def after (if frees? [(release 5)] []))
  (def answer
    (run-of [(function [(make-block 0 (concat instrs [(kind-of kind 9 5)] after)
                                    (ret 9))]) k]))
  (assert (= [] (get answer :verdicts)) (string kind " of " name ": no verdict"))
  (get answer :result))

(def types
  {:nil :nil
   :empty :list
   :bool :boolean
   :int :integer
   :float :float
   :keyword :keyword
   :symbol :symbol
   :native :native-fn
   :array-mut :@array
   :array :array
   :pair :list
   :closure :closure
   :struct :struct
   :struct-mut :@struct})

; Each type check, and the samples it is true for.
(def checks
  {:is-nil |:nil|
   :is-empty |:empty|
   :is-bool |:bool|
   :is-int |:int|
   :is-float |:float|
   :is-keyword |:keyword|
   :is-symbol-check |:symbol|
   :is-pair |:pair|
   :is-array |:array|
   :is-array-mut |:array-mut|
   :is-closure |:closure|
   :is-struct |:struct|
   :is-struct-mut |:struct-mut|
   :is-set ||
   :is-set-mut ||
   :is-string ||
   :is-bytes ||
   :is-box ||
   :is-fiber ||})

(each sample in samples
  (let [name (get sample 0)]
    (assert (= (get types name) (answer-of :type-of sample))
            (string "the type of " name))
    (assert (= (if (has? |:array :array-mut| name) 2 0)
               (answer-of :array-mut-len sample))
            (string "the ArrayMutLen of " name))
    (each kind in (keys checks)
      (assert (= (has? (get checks kind) name) (answer-of kind sample))
              (string kind " of " name)))))

(each kind in [:type-of :array-mut-len :is-box :is-nil]
  (expect-stop (stop-of [(const-of 0 7) (cell-of 1 0) (kind-of kind 2 1)] 2)
               :bad-operand kind [nil 2] nil (string kind " of a cell")))

(println "leek-types: ok")
