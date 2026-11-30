(elle/epoch 19)
# audited: 2026-11-29
# std/compress round-trips gzip, zlib, raw deflate and zstd, and frees every C buffer a call takes.
# docs/libraries.md
#
# The file gates on libz and libzstd: if either cannot load, it raises a loud
# :gated, so `elle test` records a file-level skip with a reason. The gate is
# an eager def, so it fires while the file sets up, before any test runs.
# Never (exit 0): under the runner that would kill the process mid-run.
(def _compress-libs
  (let [z (protect (ffi/native "libz.so"))
        zstd (protect (ffi/native "libzstd.so"))]
    (if (and (get z 0) (get zstd 0))
      true
      (error (struct :error :gated :reason "libz.so or libzstd.so not installed")))))

(def z ((import "std/compress")))

## gzip roundtrip
(let* [c (z:gzip "hello world")
       d (z:gunzip c)]
  (assert (= d (bytes "hello world")) "gzip roundtrip"))

## gzip with custom level
(let* [c (z:gzip "hello world" 1)
       d (z:gunzip c)]
  (assert (= d (bytes "hello world")) "gzip level 1"))

## zlib roundtrip
(let* [c (z:zlib "hello world")
       d (z:unzlib c)]
  (assert (= d (bytes "hello world")) "zlib roundtrip"))

## raw deflate roundtrip
(let* [c (z:deflate "hello world")
       d (z:inflate c)]
  (assert (= d (bytes "hello world")) "deflate roundtrip"))

## zstd roundtrip
(let* [c (z:zstd "hello world")
       d (z:unzstd c)]
  (assert (= d (bytes "hello world")) "zstd roundtrip"))

## zstd with custom level
(let* [c (z:zstd "hello world" 1)
       d (z:unzstd c)]
  (assert (= d (bytes "hello world")) "zstd level 1"))

## bytes input
(assert (= (z:gunzip (z:gzip (bytes "test"))) (bytes "test")) "bytes input gzip")
(assert (= (z:unzstd (z:zstd (bytes "test"))) (bytes "test")) "bytes input zstd")

## compression reduces size on compressible data
(let [big (string/join (map (fn [_] "hello ") (->list (range 100))) "")]
  (assert (< (length (z:gzip big)) (length (bytes big))) "gzip compresses")
  (assert (< (length (z:zstd big)) (length (bytes big))) "zstd compresses"))

## empty input
(assert (= (z:gunzip (z:gzip "")) (bytes "")) "gzip empty")
(assert (= (z:unzlib (z:zlib "")) (bytes "")) "zlib empty")
(assert (= (z:inflate (z:deflate "")) (bytes "")) "deflate empty")
(assert (= (z:unzstd (z:zstd "")) (bytes "")) "zstd empty")

## every C buffer a call takes is freed
# Each call copies its input into a C buffer with ffi/pin, which the caller
# must free. The counter-factual freed no pin, so forty calls over a megabyte
# raised the peak resident set by about forty megabytes: 52 MB for zstd and
# 39 MB for gzip. The bound is a quarter of what the calls handed in.
#
# As many calls run before the window opens as inside it, so the JIT compiles
# every function the calls reach before the first reading. A compile inside
# the window raised the peak by its own memory: 9 MB for zstd on Linux, and
# 20 MB for gzip on macOS under the default threshold.
(let [big (bytes (string/repeat "a" 1000000))
      calls 40]
  (defn peak-kb []
    (get (sys/rusage) :max-rss-kb))
  (each [name compress] in [["zstd" z:zstd] ["gzip" z:gzip]]
    (each _ in (range calls)
      (compress big))
    (let [before (peak-kb)]
      (each _ in (range calls)
        (compress big))
      (let [growth (- (peak-kb) before)]
        (assert (< growth (/ (* calls 1000) 4))
                (string name " frees its input's buffer: the peak rose " growth
                        " KiB over " calls " calls of 1 MB"))))))

(println "compress: all tests passed")
