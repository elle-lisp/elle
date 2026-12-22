# Random lengths

<!-- audited: 2026-12-21 -->

A random case draws the length of `(draw g lo hi)` short in early cases, longer in later ones, and `lo` or `hi` one time in 8.

`(draw g lo hi)` draws its length as one choice, the length less `lo`
([check](../check.md)). The enumeration and a replay answer that choice as
they answer any draw. A random case decides the choice by the steps below,
and records it, so a replay of the case makes the same length.

| Step | What it decides |
|------|-----------------|
| an edge | one draw in 8 answers 0 or `hi - lo`, each as often as the other |
| the cap | otherwise, random case `i` of `t` caps the choice at `c`, which is `(hi - lo) * (i + 1) / t` rounded up |
| the width | a width `w` from 0 to `k`, each as often as any other, where `k` is the least integer with `2^k > c` |
| the choice | a choice from 0 to the smaller of `2^w - 1` and `c`, each as often as any other |

So an early case draws a short length, and the cap grows until the last case
of a run reaches `hi`. The cap rounds up, so a case can draw past `lo` even
when `hi - lo` is smaller than `t`. Under the cap, each width is as likely as
any other, so a short length is far more likely than a long one. A length of
`lo` or `hi` comes from the edges in any case. A draw whose `lo` is `hi` has
one choice, and reads nothing from the stream to decide it.

| Caller | `t` | `i` |
|--------|-----|-----|
| `check:run`, `check:assert` | `:trials` | how many random cases the run made before this one, each skipped case included |
| `check:sample` | `:count` | how many cases the sample made before this one, each skipped case included |
| a variation of `:explain` ([explaining a case](explain.md)) | 1 | 0 |

`i + 1` counts at most `t`, so once the cases that skip push `i` to `t` or
past it, the cap stays at `hi - lo`.

```lisp
(def check ((import "std/check")))
(def xs (check:array-of (check:bool) 1000))
(def seen @[])
(check:run xs (fn [v] (push seen (length v)) true) :depth 0 :trials 200)
(defn capped? [n i t]
  (or (= n 1000) (<= n (/ (+ (* 1000 (+ i 1)) (- t 1)) t))))
(assert (all? (fn [i] (capped? (get seen i) i 200)) (range 200))
        "each length is hi, or at most the cap of its case")
(def his (length (filter (fn [n] (= n 1000)) seen)))
(assert (<= 3 his 30) "about one case in 16 draws the edge hi")
(def rest (filter (fn [n] (< n 1000)) seen))
(assert (< (/ (fold + 0 rest) (length rest)) 120)
        "the widths favor short lengths: a uniform choice under the cap averages 250")
(def sampled (map length (check:sample xs :count 10)))
(assert (all? (fn [i] (capped? (get sampled i) i 10)) (range 10))
        "a sample ramps over its count")
```
