(elle/epoch 22)
; audited: 2026-12-14
; The clean units of leek's tests that read an element by an OrNil kind, or a leaf by a Has: leek gives each of them no verdict.
; src/leek/plant.md
; tests/lang/overview.md

(fn []
  (def {:array-of array-of
        :const-of const-of
        :function function
        :has-of has-of
        :kind-of kind-of
        :length-of length-of
        :make-block make-block
        :move-of move-of
        :pair-of pair-of
        :release release
        :ret ret
        :template-of template-of} ((import "./helpers")))

  (def text "abc, a leaf of text")

  (defn text-holds [key]
    "A function that returns whether `text` holds the string KEY."
    (function [(make-block 0
                           [(template-of 0 text)  ; 0  s, region 0
                            (template-of 1 key)  ; 1  t, region 1
                            (has-of 2 0 1)  ; 2
                            (release 0)  ; 3
                            (release 1)]  ; 4
                           (ret 2))]))  ; 5

  ; y is read out of the pair p, which owns x, and p is freed after the read.
  (def or-nil-twin
    (function [(make-block 0
                           [(array-of 0 [])  ; 0  x, region 0
                            (const-of 1 nil)  ; 1
                            (pair-of 2 0 1)  ; 2  p, region 1
                            (move-of 0 :into 2)  ; 3  p owns x
                            (kind-of :first-or-nil 3 2)  ; 4  y is x
                            (length-of 4 3)  ; 5  reads y
                            (release 2)]  ; 6
                           (ret 4))]))  ; 7
  {:or-nil-twin or-nil-twin :held-text text :text-holds text-holds})
