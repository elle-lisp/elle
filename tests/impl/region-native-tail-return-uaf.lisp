(elle/epoch 22)
; audited: 2026-12-14
; A function whose tail returns a pass-through native's heap result hands its caller a live value.
; docs/impl/region/rules.md
;
; `(first xs)`, `(get xs 0)` and the call-index `(xs 0)` each return a value that
; lives in another region, with one pass-through retain. In tail position the
; native's fall-through (`tail_call_inner`, src/vm/call.rs) runs the compiler's
; post-`TailCall` block, and its `Return` must retain a heap result (Rules 4, 5
; and 8). Without that retain, the caller's `DecrefValueRegion` frees the result
; under the caller's own read. An immediate result needs no retain.
;
; The sidecar arms guardfree, so a freed page faults at the read. Without
; guardfree the page is not yet reused, and the value reads back intact. The
; collection call-index takes the same return path as `first` and `get`, so the
; retain belongs to the native-tail return, not to `call_collection`. A tail that
; returns `(map ...)` or `(filter ...)` is region-hof-tail-return-uaf.lisp.
;
; Each element is `"xyz-heap-elem"`, 13 bytes: a string of 8 bytes or fewer
; lives in its value, so the accessor would hand back no heap result
; (docs/impl/inline.md).

; ── controls: the result goes to a borrowing native, not back to the caller ───
; The same accessors, with the heap result handed to `length`, which borrows it
; and answers an immediate. They pass whether or not the retain is there, so a
; failure here is the harness.
;
; Each loop runs 500 times: far past the JIT threshold of 10 calls, and inside
; the guardfree mapping budget (vm.max_map_count). Guardfree keeps one PROT_NONE
; mapping per freed page, so a much longer loop aborts on mmap exhaustion rather
; than on a use-after-free.

(defn ctl_first (xs)
  (length (first xs)))
(defn ctl_get (xs)
  (length (get xs 0)))
(defn ctl_call (xs)
  (length (xs 0)))

; ── subjects: tail-return the heap pass-through result ─────────────────────────
(defn ret_first (xs)
  (first xs))
(defn ret_get (xs)
  (get xs 0))
(defn ret_call (xs)
  (xs 0))

; ── controls run first (must stay correct) ─────────────────────────────────────
(var c 0)
(var rc1 0)
(while (%lt c 500)
  (assign rc1 (ctl_first (list (concat "xyz" "-heap-elem"))))
  (assign rc1 (ctl_get [(concat "xyz" "-heap-elem")]))
  (assign rc1 (ctl_call [(concat "xyz" "-heap-elem")]))
  (assign c (%add c 1)))
(assert (= rc1 13)
        "control: borrowing-consumer accessor mis-read (harness broken)")

; ── witnesses: each tail-returned heap result must survive the caller's borrow ──
(var i 0)
(var a "")
(var b "")
(var d "")
(while (%lt i 500)
  (assign a (ret_first (list (concat "xyz" "-heap-elem"))))
  (assign b (ret_get [(concat "xyz" "-heap-elem")]))
  (assign d (ret_call [(concat "xyz" "-heap-elem")]))
  (assign i (%add i 1)))
(assert (= a "xyz-heap-elem")
        "(first xs) tail-returned: result freed under the caller's borrow")
(assert (= b "xyz-heap-elem")
        "(get xs 0) tail-returned: result freed under the caller's borrow")
(assert (= d "xyz-heap-elem")
        "(xs 0) call-index tail-returned: result freed under the caller's borrow")

(println "region-native-tail-return-uaf: ok")
