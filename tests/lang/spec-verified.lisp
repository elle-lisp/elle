(elle/epoch 22)
; audited: 2026-12-23
; Every fence of the spec documents on units the verifier accepts, and values the fiber takes, holds its claims.
; docs/spec.md

(def spec ((import "./spec/fences.lisp")))

(spec:check-group :verified)

(println "spec-verified: ok")
