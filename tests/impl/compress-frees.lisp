(elle/epoch 22)
;; audited: 2026-12-21
;; std/compress frees every C buffer a call takes.
;; docs/libraries.md
;; docs/test-gauges.md
;;
;; The file reads the resident set of its process, so it needs a process of
;; its own. A language test shares the runner's process, and the runner's own
;; work moves that resident set. The charge pass leaves the file out for the
;; same reason.
;;
;; The file gates on libz and libzstd: if either cannot load, it raises a loud
;; :gated, and the runner records a skip with the reason.
(def _compress-libs
  (let [z (protect (ffi/native "libz.so"))
        zstd (protect (ffi/native "libzstd.so"))]
    (if (and (get z 0) (get zstd 0))
      true
      (error {:error :gated :reason "libz.so or libzstd.so not installed"}))))

(def z ((import "std/compress")))

; Each call copies its input into a C buffer with ffi/pin, which the caller
; must free. The counter-factual freed no pin, so eighty calls over a
; megabyte raised the resident set by 75 to 78 MB; with every pin freed it
; rose at most 4 MB. The bound is a quarter of what the calls handed in. Forty
; calls under the eager profile rose 10 MB once with every pin freed, over a
; quarter of forty.
;
; The reading is the resident set now, not its peak. A peak only rises, so a
; leak that stays below an earlier peak never moves it: in a child of
; `elle-rig test --isolate`, a peak of 125 MB hid the whole 40 MB a leak of
; zstd's pin left resident.
;
; As many calls run before the window opens as inside it, so the JIT compiles
; every function the calls reach before the first reading, and its memory is
; resident before the window opens.
(let [big (bytes (string/repeat "a" 1000000))
      calls 80]
  (defn resident-kb []
    (/ (first (debug/memory)) 1024))
  (each [name compress] in [["zstd" z:zstd] ["gzip" z:gzip]]
    (each _ in (range calls)
      (compress big))
    (let [before (resident-kb)]
      (each _ in (range calls)
        (compress big))
      (let [growth (- (resident-kb) before)]
        (assert (< growth (/ (* calls 1000) 4))
                (string name " frees its input's buffer: the resident set rose "
                        growth " KiB over " calls " calls of 1 MB"))))))
