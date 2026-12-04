(elle/epoch 22)
; audited: 2026-12-02
; Leek gives :twice where a free reaches a region already freed, whether the Release names it or its owner's free does.
; src/leek/overview.md
;
; The counter-factual: a leek that checked the named region alone would see
; nothing in `owner`, where the second free reaches x through m. A leek that
; ignored the Move would report x unreached in `owner-twin`. A Release gives
; no use, so neither case is :stale.

(def {:array-of array-of
      :const-of const-of
      :expect-run expect-run
      :function function
      :leek leek
      :make-block make-block
      :move-of move-of
      :release release
      :ret ret} ((import "./leek/helpers")))
(def {:owner-twin owner-twin} ((import "./leek/units")))

(def again
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (release 0)  ; 1
                          (release 0)  ; 2
                          (const-of 1 nil)]  ; 3
                         (ret 1))]))  ; 4
(expect-run (leek [again]) nil
            [{:verdict :twice :at [nil 2] :region 0 :freed [nil 1]}]
            "a Release of a freed region")

(def owner
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  x, region 0
                          (array-of 1 [0])  ; 1  m, region 1
                          (move-of 0 :into 1)  ; 2  m owns x
                          (release 0)  ; 3
                          (release 1)  ; 4  frees m, and x again
                          (const-of 2 nil)]  ; 5
                         (ret 2))]))  ; 6
(expect-run (leek [owner]) nil
            [{:verdict :twice :at [nil 4] :region 0 :freed [nil 3]}]
            "a container's free reaching an element freed before")

(expect-run (leek [owner-twin]) nil [] "a container's free alone")

(println "leek-twice: ok")
