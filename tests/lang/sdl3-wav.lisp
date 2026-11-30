(elle/epoch 19)
# audited: 2026-11-29
## sdl/load-wav answers a WAV file's spec and samples, and frees the buffer SDL handed it.
## lib/sdl3/device.lisp
##
## SDL_LoadWAV hands the caller its samples in a buffer the caller frees with
## SDL_free. The counter-factual copied the samples and freed nothing, so
## forty loads of a megabyte raised the peak resident set by about forty
## megabytes. The bound is a quarter of what the loads read. No subsystem
## starts, so no display or audio device is needed. The file is gated on
## libSDL3.

(def sdl
  (let [r (protect ((import "std/sdl3")))]
    (gate! (get r 0) "sdl3-wav: FFI or libSDL3 is unavailable" (get r 1))))

(defn le [n width]
  "The WIDTH little-endian bytes of N."
  (apply bytes (map (fn [i] (bit/and (bit/shr n (* 8 i)) 0xff)) (range width))))

(defn wav-bytes [n-samples]
  "A mono 8-bit PCM WAV file at 8000 Hz, holding N-SAMPLES samples."
  (concat (bytes "RIFF") (le (+ 36 n-samples) 4) (bytes "WAVE") (bytes "fmt ")
          (le 16 4) (le 1 2) (le 1 2) (le 8000 4) (le 8000 4) (le 1 2) (le 8 2)
          (bytes "data") (le n-samples 4) (bytes (string/repeat "a" n-samples))))

(def samples 1000000)
(def loads 40)

(with-temp-dir dir
  (def path (path/join dir "tone.wav"))
  (let [p (port/open path :write)]
    (port/write p (wav-bytes samples))
    (port/close p))

  ## ── 1. a load answers the file's spec and samples ──────────────────

  (let [w (sdl:load-wav path)]
    (assert (= (get w :spec) {:format 8 :channels 1 :freq 8000})
            (string "load-wav: the spec, got " (get w :spec)))
    (assert (= (get w :length) samples)
            (string "load-wav: the length, got " (get w :length)))
    (assert (= (length (get w :data)) samples) "load-wav: every sample"))

  (println "  1. load-wav answers the spec and the samples")

  ## ── 2. a load frees SDL's buffer ───────────────────────────────────

  (defn peak-kb []
    (get (sys/rusage) :max-rss-kb))
  (each _ in (range 3)
    (sdl:load-wav path))
  (let [before (peak-kb)]
    (each _ in (range loads)
      (sdl:load-wav path))
    (let [growth (- (peak-kb) before)]
      (assert (< growth (/ (* loads (/ samples 1000)) 4))
              (string "load-wav frees SDL's buffer: the peak rose " growth
                      " KiB over " loads " loads of 1 MB")))))

(println "  2. load-wav frees the buffer SDL handed it")
