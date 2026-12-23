(elle/epoch 22)
; audited: 2026-12-23
; Every fence of the spec documents on functions that call each other holds its claims, and its source compiles.
; docs/spec.md

(def spec ((import "./spec/fences.lisp")))

(spec:check-group :recursion)

(println "spec-recursion: ok")
