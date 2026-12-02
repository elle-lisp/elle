(elle/epoch 22)
; audited: 2026-12-01
; The clean units of leek's tests that hold one function: leek gives each of them no verdict.
; src/leek/plant.md
; tests/lang/overview.md

(defn pair-reader [kind]
  "A function that makes the pair (1) and returns what KIND reads out of it."
  (function [(make-block 0
                         [(const-of 0 1)  ; 0
                          (const-of 1 ())  ; 1
                          (pair-of 2 0 1)  ; 2
                          (part-of kind 3 2)  ; 3
                          (release 2)]  ; 4
                         (ret 3))]))  ; 5

; The parameter chooses the arm, and the array holds the parameter and nil.
(def chooses
  (function [(make-block 0
                         [{:kind :param :dst 0 :index 0}  ; 0
                          (const-of 1 nil)  ; 1
                          (array-of 2 [0 1])  ; 2
                          (length-of 3 2)  ; 3
                          (release 2)]  ; 4
                         {:kind :branch :cond 0 :then-label 1 :else-label 2})  ; 5
             (make-block 1 [] (ret 3))  ; 6
             (make-block 2 [(const-of 4 :no)] (ret 4))]  ; 7 8
            :params 1))

(def frees-nothing
  (function [(make-block 0 [(const-of 0 nil) (release 0)] (ret 0))]))

(def owner-twin
  (function [(make-block 0
                         [(array-of 0 []) (array-of 1 [0]) (move-of 0 :into 1)
                          (release 1) (const-of 2 nil)] (ret 2))]))

; x moves into m, then out of m by a Pop and a Move to the fiber, so the
; release of m leaves y alive.
(def popped
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  m, region 0
                          (array-of 1 [])  ; 1  x, region 1
                          (native-of 9 "%push-array-mut")  ; 2
                          (call-of 3 9 [0 1])  ; 3  m holds x
                          (move-of 1 :into 0)  ; 4  m owns x
                          (pop-of 4 0)  ; 5  y is x
                          (move-of 4)  ; 6  the fiber owns y
                          (release 0)  ; 7
                          (length-of 5 4)  ; 8  reads y
                          (release 4)]  ; 9
                         (ret 5))]))  ; 10

(def immediates
  (function [(make-block 0
                         [(const-of 0 1)  ; 0
                          (array-of 1 [0])  ; 1  m, region 0
                          (move-of 0 :into 1)  ; 2  moves nothing
                          (move-of 1)  ; 3  changes nothing
                          (length-of 2 1)  ; 4
                          (release 1)]  ; 5
                         (ret 2))]))  ; 6

(def stored-twin
  (function [(make-block 0
                         [(array-of 0 []) (native-of 1 "array")
                          (call-of 2 1 [0]) (move-of 0 :into 2) (length-of 3 0)
                          (release 2)] (ret 3))]))

(def frozen-twin
  (function [(make-block 0
                         [(array-of 0 []) (array-of 1 [0]) (move-of 0 :into 1)
                          (native-of 2 "%freeze") (call-of 3 2 [1]) (release 3)
                          (release 1) (const-of 4 nil)] (ret 4))]))

; A mutable copy of a constant array of immediates, released after its length is read.
(def thawed-twin
  (function [(make-block 0
                         [(template-of 0 [1 2]) (native-of 1 "%thaw")
                          (call-of 2 1 [0]) (length-of 3 2) (release 2)
                          (release 0)] (ret 3))]))

(def itself
  (function [(make-block 0
                         [(array-of 0 []) (const-of 1 7)
                          (native-of 2 "%push-array-mut") (call-of 3 2 [0 1])]
                         (ret 3))]))

; x and y hold equal values. a holds both and owns both, so nothing else has
; to reach either once its register lets go.
(def equals
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (array-of 1 [])  ; 1  y, region 1
                          (native-of 2 "@array")  ; 2
                          (call-of 3 2 [0 1])  ; 3  a, region 2, holds x and y
                          (move-of 0 :into 3)  ; 4  a owns x
                          (move-of 1 :into 3)  ; 5  a owns y
                          (const-of 0 nil)  ; 6  the register lets go of x
                          (const-of 1 nil)  ; 7  the register lets go of y
                          (length-of 4 3)  ; 8
                          (release 3)]  ; 9
                         (ret 4))]))  ; 10

; insert stores its third argument into its first, at the index of its second.
(def inserted
  (function [(make-block 0
                         [(const-of 0 1)  ; 0
                          (array-of 1 [0])  ; 1  m, region 0
                          (const-of 2 0)  ; 2
                          (array-of 3 [])  ; 3  x, region 1
                          (native-of 4 "insert")  ; 4
                          (call-of 5 4 [1 2 3])  ; 5  m holds x
                          (move-of 3 :into 1)  ; 6  m owns x
                          (length-of 6 1)  ; 7
                          (release 1)]  ; 8
                         (ret 6))]))  ; 9

; @array's fresh mutable result owns x once it moves there, and takes a push.
(def grown
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (native-of 1 "@array")  ; 1
                          (call-of 2 1 [0])  ; 2  a, region 1, holds x
                          (move-of 0 :into 2)  ; 3  a owns x
                          (const-of 3 5)  ; 4
                          (native-of 4 "%push-array-mut")  ; 5
                          (call-of 5 4 [2 3])  ; 6
                          (length-of 6 2)  ; 7
                          (release 2)]  ; 8
                         (ret 6))]))  ; 9

; m holds itself, which needs no Move, and the release of m frees m alone.
(def self
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (array-of 1 [])  ; 1  m, region 1
                          (native-of 2 "%push-array-mut")  ; 2
                          (call-of 3 2 [1 1])  ; 3
                          (release 0)  ; 4
                          (release 1)  ; 5
                          (const-of 4 nil)]  ; 6
                         (ret 4))]))  ; 7

(def owned-twin
  (function [(make-block 0
                         [(array-of 0 []) (array-of 1 [0]) (move-of 0 :into 1)
                          (length-of 2 0) (release 1)] (ret 2))]))

(def through-twin
  (function [(make-block 0
                         [(array-of 0 []) (array-of 1 [0]) (move-of 0 :into 1)
                          (array-of 2 [0]) (length-of 3 2) (release 1)
                          (release 2)] (ret 3))]))

(def dropped-twin
  (function [(make-block 0 [(array-of 0 []) (length-of 1 0) (release 0)] (ret 1))]))

; The result reaches m, and m owns x.
(def returned
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (array-of 1 [0])  ; 1  m, region 1
                          (move-of 0 :into 1)]  ; 2  m owns x
                         (ret 1))]))  ; 3

(def again-twin
  (function [(make-block 0 [(const-of 0 true)] {:kind :jump :target 1 :args [0]})
             (make-block 1 [(array-of 2 []) (release 2) (const-of 3 false)]
                         {:kind :branch
                          :cond 1
                          :then-label 1
                          :then-args [3]
                          :else-label 2} :params [1])
             (make-block 2 [(const-of 4 nil)] (ret 4))]))

; The function answers its second parameter.
(def picks (function [(make-block 0 [(param-of 0 1)] (ret 0))] :params 2))

; three-steps takes three steps.
(def three-steps
  (function [(make-block 0 [(const-of 0 nil) (release 0)] (ret 0))]))
