(elle/epoch 22)
; audited: 2026-12-14
; The outside owns the region of a heap constant: leek makes it once, reports it never, and refuses each step that would free or move it.
; src/leek/overview.md
;
; The counter-factuals: a leek that gave a constant's region to the fiber
; would report it unreached at the Return of each reader, and would run past
; both Moves. A leek that made a region at each load would answer false for
; two loads of `text`, in one frame or in two. A leek that knew a constant by
; `identical?` would answer true for `text` and `twin`, and make one region.
; A leek whose Release freed any region would run past the Release of a
; constant. A leek that read every constant as a template would stop at the
; closure of the host with :no-rule. A leek that handed a native the closure
; of the host would raise at `%first`, as it does where a native raises. One
; that read no items would answer 7, the head of the pair that holds the
; closure.
;
; The trap: a native that keeps its argument tells nothing here. `@array` and
; `%freeze` each answer a value that holds the closure, and leek stops with
; :no-rule at a heap value a native made, whatever it refused before the call.

(def {:array-of array-of
      :call-of call-of
      :const-of const-of
      :expect-run expect-run
      :expect-stop expect-stop
      :function function
      :kind-of kind-of
      :leek leek
      :length-of length-of
      :make-block make-block
      :move-of move-of
      :native-of native-of
      :pair-of pair-of
      :part-of part-of
      :release release
      :ret ret
      :stop-of stop-of
      :value-of value-of} ((import "./leek/helpers")))
(def {:borrows-constant borrows-constant
      :calls-constant calls-constant
      :constant-pair constant-pair
      :constant-reader constant-reader
      :loads-text loads-text
      :text text
      :twin twin} ((import "./leek/outside")))

(each [value read want what] in [[text (kind-of :type-of 1 0) :string
                                  "a string constant"]
                                 [(bytes 1 2) (kind-of :is-bytes 1 0) true
                                  "a bytes constant"]
                                 [[1 2] (length-of 1 0) 2 "an array constant"]
                                 [(pair 1 2) (part-of :rest 1 0) 2
                                  "a pair constant"]]
  (expect-run (leek [(constant-reader value read)]) want []
              (string what " that no step frees")))

(def once (leek [(constant-pair text text)]))
(expect-run once true [] "two loads of one constant write one pointer")
(assert (= [{:made [nil 0] :freed nil}] (get once :regions))
        "one constant has one region, made at its first load")

(def apart (leek [(constant-pair text twin)]))
(expect-run apart false [] "two constants that hold equal values")
(assert (= [{:made [nil 0] :freed nil} {:made [nil 1] :freed nil}]
           (get apart :regions)) "each of two equal constants has a region")

(expect-run (leek [calls-constant loads-text]) true []
            "a constant loaded in two frames has one region")
(expect-run (leek [borrows-constant]) :string []
            "a free of the array that holds a constant frees the array alone")

(each [instrs kind what] in [[[(release 0)] :release "a Release"]
                             [[(move-of 0)] :move "a Move to the fiber"]
                             [[(array-of 1 [0]) (move-of 0 :into 1)] :move
                              "a Move into a container"]]
  (expect-stop (stop-of (concat [(value-of 0 text)] instrs) 0) :bad-operand kind
               [nil (length instrs)] nil (string what " of a constant")))

(each [value what] in [['(1 2) "a list of two pairs"]
                       [[text] "an array that holds a string"]
                       [{:a 1} "a struct"] [@[1] "a mutable array"]]
  (expect-stop (stop-of [(value-of 0 value)] 0) :no-rule :value-const [nil 0]
               nil (string "a constant that is " what)))

; A closure of the host is no region, and nothing of the unit runs it.
(def host (fn [] 1))
(def loaded (leek [(function [(make-block 0 [(value-of 0 host)] (ret 0))])]))
(assert (%identical? host (get loaded :result))
        "a ValueConst of a closure of the host writes the closure itself")
(assert (= [[] []] [(get loaded :verdicts) (get loaded :regions)])
        "a closure of the host makes no region")

(expect-run (leek [(constant-reader host (kind-of :type-of 1 0))]) :closure []
            "the type of a closure of the host")
(expect-run (leek [(constant-reader host (kind-of :is-closure 1 0))]) true []
            "a closure of the host is a closure")

(expect-stop (stop-of [(value-of 0 host) (call-of 1 0 [])] 1) :no-rule
             :call [nil 1] nil "a Call of a closure of the host")
(expect-stop (stop-of [(value-of 0 host) (native-of 1 "%first")
                       (call-of 2 1 [0])] 2) :no-rule :call [nil 2] "%first"
             "a native handed a closure of the host")
(expect-stop (stop-of [(value-of 0 host)  ; 0
                       (const-of 1 7)  ; 1
                       (pair-of 2 1 0)  ; 2  p, region 0, holds the closure
                       (native-of 3 "%first")  ; 3
                       (call-of 4 3 [2])] 4)  ; 4
             :no-rule :call [nil 4] "%first"
             "a native handed a pair that holds a closure of the host")

(println "leek-outside: ok")
