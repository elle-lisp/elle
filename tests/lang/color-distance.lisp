(elle/epoch 22)
; audited: 2026-12-23
; std/color: distance answers the CIEDE2000 difference its authors publish, whatever space the colors come in.
; docs/stdlib/color.md
;
; The trap: the rotation term is near 0 unless the mean hue is near 275
; degrees, so a wrong one passes any test of reds, greens and yellows. The
; first six pairs sit near that hue. Only a color outside sRGB shows a clamp on
; the way to Lab.

(def color ((import "std/color")))

(defn near? [a b tolerance]
  (< (abs (- a b)) tolerance))

; ── The published pairs ──────────────────────────────────────────────

; L a b of each color, then the difference to four decimals: the test data of
; Sharma, Wu and Dalal, "The CIEDE2000 Color-Difference Formula" (2005).
(def published
  [[50.0000 2.6772 -79.7751 50.0000 0.0000 -82.7485 2.0425]
   [50.0000 3.1571 -77.2803 50.0000 0.0000 -82.7485 2.8615]
   [50.0000 2.8361 -74.0200 50.0000 0.0000 -82.7485 3.4412]
   [50.0000 -1.3802 -84.2814 50.0000 0.0000 -82.7485 1.0000]
   [50.0000 -1.1848 -84.8006 50.0000 0.0000 -82.7485 1.0000]
   [50.0000 -0.9009 -85.5211 50.0000 0.0000 -82.7485 1.0000]
   [50.0000 0.0000 0.0000 50.0000 -1.0000 2.0000 2.3669]
   [50.0000 -1.0000 2.0000 50.0000 0.0000 0.0000 2.3669]
   [50.0000 2.4900 -0.0010 50.0000 -2.4900 0.0009 7.1792]
   [50.0000 2.4900 -0.0010 50.0000 -2.4900 0.0010 7.1792]
   [50.0000 2.4900 -0.0010 50.0000 -2.4900 0.0011 7.2195]
   [50.0000 2.4900 -0.0010 50.0000 -2.4900 0.0012 7.2195]
   [50.0000 -0.0010 2.4900 50.0000 0.0009 -2.4900 4.8045]
   [50.0000 -0.0010 2.4900 50.0000 0.0010 -2.4900 4.8045]
   [50.0000 -0.0010 2.4900 50.0000 0.0011 -2.4900 4.7461]
   [50.0000 2.5000 0.0000 50.0000 0.0000 -2.5000 4.3065]
   [50.0000 2.5000 0.0000 73.0000 25.0000 -18.0000 27.1492]
   [50.0000 2.5000 0.0000 61.0000 -5.0000 29.0000 22.8977]
   [50.0000 2.5000 0.0000 56.0000 -27.0000 -3.0000 31.9030]
   [50.0000 2.5000 0.0000 58.0000 24.0000 15.0000 19.4535]
   [50.0000 2.5000 0.0000 50.0000 3.1736 0.5854 1.0000]
   [50.0000 2.5000 0.0000 50.0000 3.2972 0.0000 1.0000]
   [50.0000 2.5000 0.0000 50.0000 1.8634 0.5757 1.0000]
   [50.0000 2.5000 0.0000 50.0000 3.2592 0.3350 1.0000]
   [60.2574 -34.0099 36.2677 60.4626 -34.1751 39.4387 1.2644]
   [63.0109 -31.0961 -5.8663 62.8187 -29.7946 -4.0864 1.2630]
   [61.2901 3.7196 -5.3901 61.4292 2.2480 -4.9620 1.8731]
   [35.0831 -44.1164 3.7933 35.0232 -40.0716 1.5901 1.8645]
   [22.7233 20.0904 -46.6940 23.0331 14.9730 -42.5619 2.0373]
   [36.4612 47.8580 18.3852 36.2715 50.5065 21.2231 1.4146]
   [90.8027 -2.0831 1.4410 91.1528 -1.6435 0.0447 1.4441]
   [90.9257 -0.5406 -0.9208 88.6381 -0.8985 -0.7239 1.5381]
   [6.7747 -0.2908 -2.4247 5.8714 -0.0985 -2.2286 0.6377]
   [2.0776 0.0795 -1.1350 0.9033 -0.0636 -0.5514 0.9082]])
(assert (= 34 (length published)) "every published pair is here")

(each [l1 a1 b1 l2 a2 b2 want] in published
  (let* [c1 (color:lab l1 a1 b1)
         c2 (color:lab l2 a2 b2)
         got (color:distance c1 c2)]
    (assert (near? want got 0.0001)
            (string "published pair " c1 " " c2 ": want " want ", got " got))
    (assert (near? got (color:distance c2 c1) 0.0000001)
            (string "distance is symmetric for " c1 " " c2))))

; ── Colors given in another space ────────────────────────────────────

; Published pairs 9 to 15 sit on the jump the formula makes where two hues are
; 180 degrees apart, and the rounding of a conversion can cross it. These two
; sit away from it. No color of the first pair is in sRGB.
(each [c1 c2 want] in [[(color:lab 50 2.6772 -79.7751) (color:lab 50 0 -82.7485)
                        2.0425]
                       [(color:lab 50 2.5 0) (color:lab 73 25 -18) 27.1492]]
  (each s1 in [:xyz :lab :oklab :oklch]
    (each s2 in [:xyz :lab :oklab :oklch]
      (def got (color:distance (color:convert c1 s1) (color:convert c2 s2)))
      (assert (near? want got 0.001)
              (string "distance from " s1 " to " s2 ": want " want ", got " got)))))

; ── Colors in sRGB ───────────────────────────────────────────────────

; This pair needs no clamp, so the rotation term alone decides it.
(def magenta (color:from-rgba8 191 0 177 255))
(def teal (color:from-rgba8 9 114 133 255))
(assert (near? 40.3122 (color:distance magenta teal) 0.0001)
        "an sRGB pair whose mean hue is near 275 degrees")

(println "color-distance: all tests passed")
