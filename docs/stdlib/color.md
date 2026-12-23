# color

<!-- audited: 2026-12-23 -->

Color spaces and the conversions between them, mixing and gradients, and the CIEDE2000 distance between two colors.

The export struct at the bottom of [color.lisp](../../lib/color.lisp) lists every
call. A color is a struct that holds its `:space` and one float per component.

```lisp
(def color ((import "std/color")))
(assert (= {:space :lab :l 50.0 :a 20.0 :b -30.0} (color:lab 50 20 -30)))
```

## Spaces

`(color:convert c space)` answers the color `c` in `space`. The spaces form a
tree. Its root is linear-light sRGB, which `color:convert` passes through and
never answers.

| Space | Components | Parent |
|-------|------------|--------|
| `:srgb` | `:r` `:g` `:b`, each from 0 to 1 in gamut | linear sRGB |
| `:hsl` | `:h` in degrees, `:s` and `:l` from 0 to 1 | `:srgb` |
| `:xyz` | `:x` `:y` `:z`, where the D65 white has `:y` 1 | linear sRGB |
| `:lab` | `:l` from 0 to 100, `:a` `:b` | `:xyz` |
| `:oklab` | `:l` from 0 to 1, `:a` `:b` | linear sRGB |
| `:oklch` | `:l` from 0 to 1, `:c`, `:h` in degrees | `:oklab` |

A conversion takes the path between the two spaces in the tree. A color that is
already in `space` comes back unchanged.

The step from linear sRGB to `:srgb` clamps each channel to 0 through 1, and it
is the only step that moves an out-of-gamut color. So a conversion among
`:xyz`, `:lab`, `:oklab` and `:oklch` keeps such a color, and a conversion from
one of them to `:srgb` or `:hsl` clamps it.

```lisp
(def color ((import "std/color")))
(defn near? [a b] (< (abs (- a b)) 0.001))
(def vivid (color:lab 50 0 -82.7485))
(assert (= vivid (color:convert vivid :lab)))
(def back (color:convert (color:convert vivid :oklch) :lab))
(assert (near? -82.7485 back:b) "Oklch holds a color outside sRGB")
(def shown (color:convert (color:convert vivid :srgb) :lab))
(assert (not (near? -82.7485 shown:b)) "sRGB does not")
```

`color:mix` and `color:gradient` interpolate sRGB channels, so they clamp each
input the same way.

## Distance

`(color:distance c1 c2)` is the CIEDE2000 difference of the two colors in Lab,
with the weights `kL`, `kC` and `kH` all 1. It takes colors of any space.

The definition is the one of Sharma, Wu and Dalal, "The CIEDE2000
Color-Difference Formula" (2005). The paper publishes 34 pairs of Lab colors
with their differences to four decimals, and `color:distance` answers each of
them. This pair is the first:

```lisp
(def color ((import "std/color")))
(def d (color:distance (color:lab 50 2.6772 -79.7751) (color:lab 50 0 -82.7485)))
(assert (< (abs (- d 2.0425)) 0.0001))
```
