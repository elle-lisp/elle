(elle/epoch 22)
; audited: 2026-12-02
; Leek makes a closure that borrows its captures until a Move moves one into it, and reads each capture out of it.
; src/leek/overview.md
;
; The counter-factuals: a leek whose LoadCaptureRaw read the frame's arguments
; would answer 1 from `(caller :first)`, and one whose Param read the entry's
; arguments would answer nil from `(caller :rest)`. A leek that made a closure
; own each capture the fiber owns would draw :stale at the read of a in
; `borrows`. One that ignored the Move would report a unreached at the exit of
; `moved-in`, and see no stale read in `moved-read`. A leek that numbered a
; callee's points as its caller's would give [nil 1] in `freed-first`. One that
; read a capture without its closure would see nothing in `frees-self`. A leek
; that ran a MakeClosure it cannot match to a function would stop later, at a
; LoadCaptureRaw, or not at all.

(def {:array-of array-of
      :call-of call-of
      :capture-of capture-of
      :closure-of closure-of
      :expect-run expect-run
      :expect-stop expect-stop
      :function function
      :leek leek
      :length-of length-of
      :make-block make-block
      :move-of move-of
      :refusal-of refusal-of
      :release release
      :ret ret
      :self-of self-of} ((import "./leek/helpers")))
(def {:borrows borrows
      :caller caller
      :frees-self-twin frees-self-twin
      :measures measures
      :moved-in moved-in
      :pairs-up pairs-up
      :runs-k runs-k} ((import "./leek/calls")))

(expect-run (leek [(caller :first) pairs-up]) 7 []
            "a LoadCaptureRaw reads the closure's capture")
(expect-run (leek [(caller :rest) pairs-up]) 1 []
            "a Param reads the call's argument")

(expect-run (leek [borrows measures]) 0 []
            "a borrowed capture outlives its closure")

(expect-run (leek [moved-in measures]) 0 []
            "a capture moved into its closure dies with it")

(def moved-read
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  a, region 0
                          (closure-of 1 0 [0])  ; 1  k, region 1
                          (move-of 0 :into 1)  ; 2  k owns a
                          (call-of 2 1 [])  ; 3
                          (release 1)  ; 4
                          (length-of 3 0)]  ; 5  reads a
                         (ret 3))]))  ; 6
(expect-run (leek [moved-read measures]) 0
            [{:verdict :stale :at [nil 5] :reg 0 :region 0 :freed [nil 4]}]
            "a moved capture read after its closure's release")

; k reaches a, which is freed before the call, and the callee reads a.
(def freed-first
  (function [(make-block 0
                         [(array-of 0 [])  ; 0  a, region 0
                          (closure-of 1 0 [0])  ; 1  k, region 1
                          (release 0)  ; 2
                          (call-of 2 1 [])  ; 3  reads k
                          (release 1)]  ; 4
                         (ret 2))]))  ; 5
(expect-run (leek [freed-first measures]) 0
            [{:verdict :stale :at [nil 3] :reg 1 :region 0 :freed [nil 2]}
             {:verdict :stale :at [0 1] :reg 0 :region 0 :freed [nil 2]}]
            "a closure called after the free of its capture, and the read inside")

; Closure 0 frees itself, then reads its capture out of the freed closure.
(def frees-self
  (function [(make-block 0
                         [(self-of 0)  ; 0
                          (release 0)  ; 1  frees k
                          (capture-of 1 0)]  ; 2
                         (ret 1))]  ; 3
            :id 0 :captures ['c]))
(expect-run (leek [runs-k frees-self]) 4
            [{:verdict :stale :at [0 2] :reg nil :region 0 :freed [0 1]}]
            "a capture read out of a closure freed in its own frame")

(expect-run (leek [runs-k frees-self-twin]) 4 []
            "a closure that frees itself after its last capture read")

(defn stop-in [unit]
  "The error leek raises on UNIT."
  (refusal-of (fn [] (leek unit))))

(expect-stop (stop-in [(function [(make-block 0 [(closure-of 0 5 [])] (ret 0))])])
             :bad-operand :make-closure [nil 0] nil
             "a MakeClosure that names no function")

(expect-stop (stop-in [(function [(make-block 0 [(closure-of 0 0 [])] (ret 0))])
                       measures]) :bad-operand :make-closure [nil 0] nil
             "a MakeClosure with too few captures")

(def past (function [(make-block 0 [(capture-of 0 0)] (ret 0))] :id 0))
(expect-stop (stop-in [(function [(make-block 0
                                    [(closure-of 0 0 [])  ; 0
                                     (call-of 1 0 [])]  ; 1
                                    (ret 1))]) past]) :no-rule
             :load-capture-raw [0 0] nil
             "a LoadCaptureRaw past the capture count")

(expect-stop (stop-in [(function [(make-block 0 [(capture-of 0 0)] (ret 0))])])
             :no-rule :load-capture-raw [nil 0] nil
             "a LoadCaptureRaw in the entry function")

(expect-stop (stop-in [(function [(make-block 0 [(self-of 0)] (ret 0))])])
             :no-rule :load-self [nil 0] nil "a LoadSelf in the entry function")

(println "leek-closures: ok")
