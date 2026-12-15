(elle/epoch 22)
; audited: 2026-12-14
; The heap face of the direct-loop and native-tail probes whose originals build strings of 8 bytes or fewer.
;
; docs/impl/inline.md
; docs/impl/region/diagnostics.md
;
; A string of 8 bytes or fewer lives in its value, so it takes no region and
; no allocation. `read`, `mut-string` (probe/direct.lisp) and
; `native-tail-push-string` (probe/stdlib.lisp) build only such strings, and
; their rows pin that claim. Each sibling here drives the same shape with
; strings over 8 bytes, so a release it reads is a release of a heap string.
; The siblings live here because their originals' files sit at their size rows.

(println "── folded suite: long siblings ──")

; `read`'s argument is the value it releases. The text reads as a number,
; because a `read` that answers a symbol or a short string leaks its call
; region (#1686).
(r:rate "read-long" (fn [j] (read (string "100000000" j)))
        :on [r:objects r:allocs])

; The `:@string` arm of `push` releases the pushed value per arm, because the
; byte copy took no reference of it (probe/direct.lisp names both releases).
(r:rate "mut-string-long"
        (fn [j]
          (let [s @""]
            (push s (string "mut-string-" j))
            s)) :on [r:objects r:allocs])

; The byte-copy string push on an immutable string. The counter-factual reads 2
; regions per op.
(r:drive "native-tail-push-string-long"
         (r:stmt-run (fn [j]
                       (push (string "native-tail-" j) (string "push-long-" j))))
         :on [r:regions r:allocs])
