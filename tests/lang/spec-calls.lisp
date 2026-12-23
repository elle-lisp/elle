(elle/epoch 22)
; audited: 2026-12-23
; Every fence of the spec documents on calls, their results and fibers holds its claims, and its source compiles.
; docs/spec.md

(def spec ((import "./spec/fences.lisp")))

(spec:check-group :calls)

(println "spec-calls: ok")
