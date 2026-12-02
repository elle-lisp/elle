(elle/epoch 22)
; audited: 2026-12-02
; An adaptive MLIR policy compiles a numeric function once its calls reach the threshold, with the JIT off.
; docs/impl/mlir.md
;
; An `mlir` build starts with the JIT off.
;
; Counter-factual: the MLIR tier read the count the JIT took, and the JIT
; counts nothing while it is off. The count stayed at zero, and the function
; never compiled.
;
; The sidecar turns the graft off, so each call below stays a call.

(when (nil? (vm/config :mlir))
  (error (struct :error :gated :reason "this build carries no MLIR tier")))

(vm/config-set :mlir 3)

(defn ml-add [a b]
  (numeric!)
  (%add a b))

(defn compiles []
  (get (mlir/stats) :compiles))

(def before (compiles))
(ml-add 1 2)
(ml-add 1 2)
(assert (= (compiles) before) "two calls stay under a threshold of three")
(ml-add 1 2)
(assert (= (compiles) (+ before 1)) "the third call compiles the function")
(assert (= (ml-add 40 2) 42) "the compiled function answers")
(assert (= (compiles) (+ before 1))
        "a later call runs the engine, and compiles nothing")
