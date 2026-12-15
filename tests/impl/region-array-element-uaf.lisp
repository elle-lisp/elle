(elle/epoch 22)
; audited: 2026-12-14
; An element read by calling an array as a function outlives the array's release under its consumer.
; docs/impl/region/rules.md
;
; The array sibling of region-struct-call-index-uaf.lisp and
; region-mut-collection-call-index-uaf.lisp. A collection called as a function,
; `(a i)`, goes through `VM::dispatch_collection_call`, which mints the result
; region and takes the pass-through retain that `dispatch_native_call` takes for
; `get` and `first` (Rule 5). An array's elements live in the array's own
; region pages (docs/impl/region/model.md), so without that retain the release
; of the array at its last use, the `(a i)` itself, frees the element under the
; native that borrows it. The sidecar arms guardfree, so that read faults.
;
; The consumer is `length`, which borrows the element and answers an immediate,
; so the only region that can be freed under the borrow is the array's. A
; consumer that returns a heap value would also exercise the native tail return
; (region-native-tail-return-uaf.lisp). The `get` controls take the same shapes
; through the native path.
;
; Each element runs over 8 bytes: a shorter string lives in its value, so
; `length` would read a copy and nothing could fault (docs/impl/inline.md).
;
; Each loop runs 500 times: far past the JIT threshold of 10 calls, and inside
; the guardfree mapping budget (vm.max_map_count), since guardfree keeps one
; PROT_NONE mapping per freed page.

; ── subjects ──────────────────────────────────────────────────────

; (a) an immutable array literal, indexed by calling it.
(defn call_arr (v)
  (let [a [v]]
    (length (a 0))))

; (b) an array a native (`string/split`) produced, indexed by calling it: the
; `(parts 1)` shape of a resolv.conf parser, cut down to the call-index.
(defn call_split (s)
  (let [parts (string/split s " ")]
    (length (parts 1))))

; Controls: the same shapes through `get`, which takes the pass-through retain
; on the native path.
(defn get_arr (v)
  (let [a [v]]
    (length (get a 0))))

(defn get_split (s)
  (let [parts (string/split s " ")]
    (length (get parts 1))))

; ── witness ───────────────────────────────────────────────────────
; Direct calls, with a fresh heap value each iteration. A call-index that
; over-releases faults at the next read.

(var i 0)
(var la 0)
(var lp 0)
(while (%lt i 500)
  (assign la (call_arr (concat "abc" "-heap-elem")))
  (assign lp (call_split "aa-heap-elem bbb-heap-elem c-heap-elem"))
  (assign i (%add i 1)))

(var k 0)
(var ga 0)
(var gp 0)
(while (%lt k 500)
  (assign ga (get_arr (concat "abc" "-heap-elem")))
  (assign gp (get_split "aa-heap-elem bbb-heap-elem c-heap-elem"))
  (assign k (%add k 1)))

; Controls: a failure here is the harness, not the call-index.
(assert (= ga 13) "control: array get-index element mis-read (harness broken)")
(assert (= gp 13) "control: split get-index element mis-read (harness broken)")

; Witnesses: a call-indexed element must survive its consuming native.
(assert (= la 13)
        "(a i) call-index element over-released — array region freed under length's borrow")
(assert (= lp 13)
        "(parts i) call-index element over-released — split-array region freed under the borrow")

(println "region-array-element-uaf: ok")
