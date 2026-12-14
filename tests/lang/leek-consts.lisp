(elle/epoch 22)
; audited: 2026-12-14
; Leek writes any immediate a ValueConst holds, and a MaterializeConst makes a leaf, an array or one pair from its template.
; src/leek/rules.md
;
; The counter-factuals: a leek whose ValueConst took a native alone would stop
; at a symbol and at the empty list. A leek that made no region for a template
; would see nothing in `unfreed`. A leek that made a leaf of any heap value
; would run past the struct and the mutable array. One that took a template's
; items unread would run past `(1 2)`, whose tail is a second pair, and past
; the array and the pair that hold a string. A leek that counted the host
; value of a leaf would answer the length of `text` for its ArrayMutLen. A
; leek that kept one template in two regions would read the two leaves of
; `leaf-equals` back as one, and report the other unreached. A leek with no
; copy of a leaf would raise the host's error in `leaf-paired`.

(def {:const-of const-of
      :expect-run expect-run
      :expect-stop expect-stop
      :function function
      :kind-of kind-of
      :leek leek
      :length-of length-of
      :make-block make-block
      :part-of part-of
      :ret ret
      :stop-of stop-of
      :template-of template-of
      :value-of value-of} ((import "./leek/helpers")))
(def {:leaf-equals leaf-equals
      :leaf-paired leaf-paired
      :template-reader template-reader} ((import "./leek/consts")))

(each v in ['k () nil 7 2.5 true :k]
  (expect-run (leek [(function [(make-block 0 [(value-of 0 v)] (ret 0))])]) v []
              (string "a ValueConst of the immediate " v)))

; A template of this text makes a leaf.
(def text "abc, a leaf of text")

(each [template read want what] in [[text (kind-of :type-of 1 0) :string
                                     "the type of a string template"]
                                    [text (kind-of :is-string 1 0) true
                                     "a string template is a string"]
                                    [text (kind-of :is-bytes 1 0) false
                                     "a string template is no bytes"]
                                    [text (kind-of :array-mut-len 1 0) 0
                                     "a leaf is no array"]
                                    [(bytes 1 2) (kind-of :type-of 1 0) :bytes
                                     "the type of a bytes template"]
                                    [(bytes 1 2) (kind-of :is-bytes 1 0) true
                                     "a bytes template is bytes"]
                                    [[1 2] (length-of 1 0) 2
                                     "an array template holds its elements"]
                                    [[1 2] (kind-of :is-array 1 0) true
                                     "an array template is an array"]
                                    ['(1) (part-of :first 1 0) 1
                                     "a pair template holds its head"]
                                    ['(1) (part-of :rest 1 0) ()
                                     "a pair template holds its tail"]]
  (expect-run (leek [(template-reader template read)]) want [] what))

(each [template reason what] in [['(1 2) :no-rule "a list of two pairs"]
                                 [[text] :no-rule "an array that holds a string"]
                                 [(pair text nil) :no-rule
                                  "a pair that holds a string"]
                                 [{:a 1} :no-rule "a struct"]
                                 [@[1] :no-rule "a mutable array"]
                                 [7 :bad-operand "an immediate"]]
  (expect-stop (stop-of [(template-of 0 template)] 0) reason
               :materialize-const [nil 0] nil
               (string "a template that is " what)))

(def unfreed
  (function [(make-block 0
                         [(template-of 0 text)  ; 0  s, region 0
                          (const-of 1 nil)]  ; 1
                         (ret 1))]))  ; 2
(expect-run (leek [unfreed]) nil
            [{:verdict :unreached :at [nil 2] :region 0 :made [nil 0]}]
            "a leaf that nothing frees, made at its MaterializeConst")

(expect-run (leek [leaf-equals]) 2 []
            "two leaves of one template read back as two regions")
(expect-run (leek [leaf-paired]) :string []
            "a native takes a leaf, and its pair holds the leaf's pointer")

(println "leek-consts: ok")
