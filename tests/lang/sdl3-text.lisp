(elle/epoch 19)
# audited: 2026-11-29
## SDL3_ttf measures and draws text outside ASCII whole, and a font that does not open raises :sdl-error.
## lib/sdl3/texture.lisp
##
## SDL3_ttf reads its length argument in bytes, and `length` of a string
## counts graphemes. The counter-factual passed `(length "éé")`, 2, so SDL
## read the two bytes of one "é" and measured it as one glyph. Only the TTF
## subsystem starts, so no display is needed. The file is gated on SDL3_ttf
## and on a DejaVu Sans font, which a build machine may not have.

(def sdl
  (let [r (protect ((import "std/sdl3")))]
    (gate! (get r 0) "sdl3-text: FFI or libSDL3 is unavailable" (get r 1))))

(def font-path
  (first (filter path/exists?
                 ["/usr/share/fonts/dejavu/DejaVuSans.ttf"
                  "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"])))
(gate! font-path "sdl3-text: no DejaVu Sans font")
(gate! (first (protect (sdl:ttf-init))) "sdl3-text: SDL3_ttf is unavailable")

(defn surface-width [surface]
  "The `w` of an SDL_Surface, the int after its flags and format words."
  (ffi/read (ptr/add surface 8) :int))

(def font (sdl:open-font font-path 24))

## ── 1. a measure counts every character ─────────────────────────────

(let [one (get (sdl:text-size font "é") :width)
      two (get (sdl:text-size font "éé") :width)]
  (assert (> two one)
          (string "text-size: two é measure wider than one: " one " then " two)))

(println "  1. text-size measures all of \"éé\"")

## ── 2. a render draws every character ───────────────────────────────

(let* [white {:r 255 :g 255 :b 255 :a 255}
       one (sdl:render-text-blended font "é" white)
       two (sdl:render-text-blended font "éé" white)
       [w1 w2] [(surface-width one) (surface-width two)]]
  (sdl:destroy-surface one)
  (sdl:destroy-surface two)
  (assert (> w2 w1)
          (string "render-text-blended: two é draw wider than one: " w1
                  " then " w2)))

(println "  2. render-text-blended draws all of \"éé\"")

## ── 3. a font that does not open raises :sdl-error ──────────────────

# SDL answers NULL, which an FFI call reads as nil. The counter-factual
# tested the pointer with ptr/to-int, which raises :argument-error on nil
# before check-ptr can raise SDL's own error.
(with-temp-dir dir
  (let [[ok? err] (protect (sdl:open-font (path/join dir "none.ttf") 12))]
    (assert (not ok?) "open-font: a missing font does not open")
    (assert (= (get err :error) :sdl-error)
            (string "open-font: a missing font raises :sdl-error, got " err))))

(println "  3. a font that does not open raises :sdl-error")

(sdl:close-font font)
(sdl:ttf-quit)
