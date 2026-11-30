(elle/epoch 19)
# audited: 2026-11-29
## :pixfmt-rgba32 and :pixfmt-argb32 name SDL's byte-order formats: their channels lie in memory in the order each name spells.
## lib/sdl3/constants.lisp
##
## SDL3 defines RGBA32 and ARGB32 by the order of the bytes in memory, so on
## a little-endian host they are ABGR8888 and BGRA8888. The counter-factual
## bound them to RGBA8888 and ARGB8888, the big-endian values, whose first
## byte in memory on this host is alpha for RGBA32 and blue for ARGB32. SDL
## answers each channel's mask, and the byte that holds a mask's set bits is
## that channel's place in memory. No subsystem starts, so no display is
## needed. The file is gated on libSDL3.

(def sdl
  (let [r (protect ((import "std/sdl3")))]
    (gate! (get r 0) "sdl3-pixfmt: FFI or libSDL3 is unavailable" (get r 1))))

(def libsdl (ffi/native "libSDL3.so"))
(ffi/defbind pixel-format-details libsdl "SDL_GetPixelFormatDetails" :ptr [:u32])

(defn byte-of-mask [mask]
  "The index of the byte in memory that a 32-bit channel mask covers."
  (let [buf (ffi/malloc 4)]
    (ffi/write buf :u32 mask)
    (def found
      (first (filter (fn [i] (= 0xff (ffi/read (ptr/add buf i) :u8))) [0 1 2 3])))
    (ffi/free buf)
    found))

(defn memory-order [format]
  "The channels of FORMAT in the order their bytes lie in memory."
  (let* [details (pixel-format-details format)
         # SDL_PixelFormatDetails: format, two byte counts, two pad bytes,
         # then the R, G, B and A masks.
         places (map (fn [[channel offset]]
                       [(byte-of-mask (ffi/read (ptr/add details offset) :u32))
                        channel]) [[:r 8] [:g 12] [:b 16] [:a 20]])]
    (map (fn [[_ channel]] channel) (sort places))))

(assert (= (memory-order sdl:pixfmt-rgba32) [:r :g :b :a])
        (string "rgba32 lies in memory as r g b a, got "
                (memory-order sdl:pixfmt-rgba32)))
(assert (= (memory-order sdl:pixfmt-argb32) [:a :r :g :b])
        (string "argb32 lies in memory as a r g b, got "
                (memory-order sdl:pixfmt-argb32)))

(println "  rgba32 and argb32 lie in memory in the order they spell")
