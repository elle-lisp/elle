(elle/epoch 22)
; audited: 2026-12-14
; The clean units of leek's tests that read a region by a kind whose result is an immediate: leek gives each of them no verdict.
; src/leek/plant.md
; tests/lang/overview.md
;
; Each unit frees a region after the step that reads it, so the early free of
; planting makes that read stale.

(fn []
  (def {:array-of array-of
        :bound-of bound-of
        :call-of call-of
        :const-of const-of
        :function function
        :identical-of identical-of
        :kind-of kind-of
        :make-block make-block
        :native-of native-of
        :op-of op-of
        :pair-of pair-of
        :pop-of pop-of
        :release release
        :ret ret
        :template-of template-of} ((import "./helpers")))

  (defn src-reader [kind]
    "A function that makes the mutable array [7 7], and returns what KIND reads
   out of it."
    (function [(make-block 0
                           [(const-of 0 7)  ; 0
                            (array-of 1 [0 0])  ; 1  m, region 0
                            (kind-of kind 2 1)  ; 2
                            (release 1)]  ; 3
                           (ret 2))]))  ; 4

  ; y is popped out of m, and it is x. Leek writes the items of m back after the
  ; native's call, each as a pointer of its own, so the two registers hold two
  ; host arrays that name one region.
  (def same
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  m, region 0
                            (array-of 1 [])  ; 1  x, region 1
                            (native-of 2 "%push-array-mut")  ; 2
                            (call-of 3 2 [0 1])  ; 3  m holds x
                            (pop-of 4 0)  ; 4  y is x
                            (identical-of 5 1 4)  ; 5
                            (release 0)  ; 6
                            (release 1)]  ; 7
                           (ret 5))]))  ; 8

  ; x and y hold equal values, and they are two regions.
  (def twins
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  x, region 0
                            (array-of 1 [])  ; 1  y, region 1
                            (identical-of 2 0 1)  ; 2
                            (release 0)  ; 3
                            (release 1)]  ; 4
                           (ret 2))]))  ; 5

  (def bounded
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  x, region 0
                            (bound-of 0)  ; 1
                            (release 0)  ; 2
                            (const-of 1 nil)]  ; 3
                           (ret 1))]))  ; 4

  (def text "abc, a leaf of text")

  (defn text-compare [op other]
    "A function that returns what the Compare OP gives for `text` and the
   string OTHER, each a leaf of its own."
    (function [(make-block 0
                           [(template-of 0 text)  ; 0  s, region 0
                            (template-of 1 other)  ; 1  t, region 1
                            (op-of :compare 2 op 0 1)  ; 2
                            (release 0)  ; 3
                            (release 1)]  ; 4
                           (ret 2))]))  ; 5

  ; p holds x and q holds y, two regions of equal values, so the :eq of p and q
  ; reads two levels down.
  (def equal-inside
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  x, region 0
                            (array-of 1 [])  ; 1  y, region 1
                            (const-of 2 ())  ; 2
                            (pair-of 3 0 2)  ; 3  p, region 2, holds x
                            (pair-of 4 1 2)  ; 4  q, region 3, holds y
                            (op-of :compare 5 :eq 3 4)  ; 5
                            (release 3)  ; 6
                            (release 4)  ; 7
                            (release 0)  ; 8
                            (release 1)]  ; 9
                           (ret 5))]))  ; 10
  {:bounded bounded
   :compared-text text
   :equal-inside equal-inside
   :same same
   :src-reader src-reader
   :text-compare text-compare
   :twins twins})
