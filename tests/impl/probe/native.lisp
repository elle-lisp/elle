(elle/epoch 23)
; audited: 2026-12-30
; Native results produced by running compiled code, the byte gauge, and the value-survival assertions no rate can make.
; docs/impl/region/diagnostics.md
; docs/impl/region/clique.md
;
; ── Thunk-run native results ──────────────────────────────────────────
; `arena/allocs` produces its result by running the measured thunk on the
; driving VM. Such a result already carries its return mint, so the dispatch
; pass-through retain must not fund the caller a second time (`result_minted`).
; `arena/allocs` embeds its thunk's result in a fresh pair, so the boundary
; consumes the mint after the pair's alloc-scan counts the embedding. A second
; funding would read ~3/op: the returned closure, its letrec arena, and a
; capture cell, stranded per call. A module load returns the same shape through
; the loader, the request and the loader's fiber, and keeps nothing either.
; Both are controls at 0. The discarded-statement shape needs the DIRECT while
; run-block (a thunk's return convention would mask the over-keep).
(def import-module-dir (file/mktempdir))
(def import-module-path (string import-module-dir "/oracle-import-mod.lisp"))
(spit import-module-path
      (string "(elle/epoch 15)\n"
              "(letrec [f1 (fn [x] (+ x 1))] (fn [] {\"f1\" f1}))\n"))
(defn import-thunk []
  (defn g1 [x]
    (+ x 1))
  (fn [] {"g1" g1}))
(println "── folded suite: thunk-run native results ──")
(r:drive "import-result"
         (fn [b]
           (if (%int? b)
             (let []
               (def @j 0)
               (while (%lt j b)
                 (begin
                   (import import-module-path)
                   nil)
                 (assign j (%add j 1))))
             (error :block-not-int))) :block 25 :max 40)
(r:drive "allocs-result"
         (fn [b]
           (if (%int? b)
             (let []
               (def @j 0)
               (while (%lt j b)
                 (begin
                   (arena/allocs import-thunk)
                   nil)
                 (assign j (%add j 1))))
             (error :block-not-int))) :block 50 :max 40)
(delete-file import-module-path)
(delete-directory import-module-dir)

; ── Byte-gauge ────────────────────────────────────────────────────────
; Bump-arena bytes, not object count: a scope-dropped string must return its
; BYTES. Measured to 200 bytes/op, finer than the gauge's own epsilon, so a
; regression back to page-granular leaking would read as whole pages.
(println "── folded suite: byte-gauge ──")
(r:rate "string-bytes"
        (fn [j]
          (let [x (string "iter-" j "-padding-to-make-string-longer")]
            x)) :on [r:bytes] :block 200 :max 40 :epsilon 200.0)

; ── Value-survival correctness ────────────────────────────────────────
; Not rates — these assert a heap value SURVIVES rotation / resume, the
; correctness half of the suite the estimator does not cover.
(defn return-recur [n]
  (if (= n 0)
    (string "result-" n)
    (begin
      {:x n}
      (return-recur (%sub n 1)))))
(defn accum-recur [n acc]
  (if (= n 0) acc (accum-recur (%sub n 1) (%add acc n))))
(println "── folded suite: correctness pins ──")
(assert (= (return-recur 10000) "result-0")
        (string "return survives: " (return-recur 10000)))
(assert (= (accum-recur 10000 0) 50005000)
        (string "accumulator: " (accum-recur 10000 0)))
(let [fib (fiber/new (fn []
                       (def @i 0)
                       (while (%lt i 1000)
                         (yield (string "val-" i))
                         (assign i (%add i 1)))) |:yield|)
      vals (let [@acc @[]]
             (while (not= (fiber/status fib) :dead)
               (push acc (fiber/resume fib)))
             acc)]
  (assert (= (get vals 0) "val-0")
          (string "yield-at-scale first: " (get vals 0)))
  (assert (= (get vals 999) "val-999")
          (string "yield-at-scale last: " (get vals 999))))
(assert (= (concat [1 2] [3 4]) [1 2 3 4]) "array concat value")
(assert (= (concat "foo" "bar") "foobar") "string concat value")
; The closure-as-module's accessor still reaches its captured value after the
; module's frame is gone. The row `module-cell-read-window`
; (tests/impl/probe/concurrent.lisp) prices the fallback the frame-exit
; relocation takes for this shape. This is the property that fallback exists to
; keep. It is a value assertion because neither memory gauge can see it: the
; box release and the release routed through the box are correctly COUNTED
; either way. An inverted pair would read flat on the gauges and clean under
; `--trace=guardfree`. `assert_cells_outlive_their_readers`
; (src/lir/lower/order.rs) states the emission order itself over the finished
; blocks, and runs in every debug build over every block it lowers.
(assert (= ((get (mod-cell-immediate) :p)) (ptr/from-int 7))
        "closure-as-module accessor read back its Immediate-init capture")
(assert (= ((get (mod-cell-heap) :p)) "cap")
        "closure-as-module accessor read back its heap-init capture")
