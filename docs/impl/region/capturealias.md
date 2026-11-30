# Two captures of one value

<!-- audited: 2026-11-30 -->

A closure adopts a captured region once, however many of its captures hold a value in that region.

[The capture adopt](adopt.md) owns the edge this document refines. A closure
adopts each captured member at its construction, and
[the ownership forest](ownership.md) gives a region one owner, once. Two
captures of one closure can name one region, and the lowerer then meets that
region at each of them.

## Equal regions adopt once

When `b` is bound to `a`, the captures of `a` and `b` name the same regions,
and at run time their values lie in one region. The lowerer adopts a member at
the first capture that names it. A later capture whose regions are all adopted
already takes no adopt and no retain, as the first capture took no retain.

```lisp
(assert (= (let [a @[] b a] ((fn [] (push a 1) (length b)))) 1)
        "a push through one capture shows through the other")
```

## Unequal regions refuse

When `b` is bound to `(if c a @[])`, the capture of `b` names the region of `a`
and a fresh region. Only the run decides which of the two holds the value of
`b`. An adopt at `b` adopts the region of `a` a second time on one path, and a
skipped adopt leaks the fresh region on the other. So a region is never ownable
when two captures of one closure name it with unequal sets of regions. Every
cut then refuses the subtree that holds it, and the captures keep the
per-region-RC baseline.

```lisp
(defn second-capture [c]
  (let [a @[] b (if c a @[])] ((fn [] (push a 1) (length b)))))
(assert (= (second-capture true) 1) "b holds the array a holds")
(assert (= (second-capture false) 0) "b holds a fresh array")
```

## Pins

- `two_captures_of_one_value_take_one_adopt_edge` and
  `captures_naming_unequal_regions_refuse_the_subtree` in
  [region::infer::tests::adopt::alias](../../../src/hir/region/infer/tests/adopt/alias.rs).
- `two_captures_of_one_value_emit_one_adopt` in
  [lir::lower::tests::alias](../../../src/lir/lower/tests/alias.rs).
- `two_captures_of_one_value_run_clean` and
  `captures_naming_unequal_regions_run_clean` in
  [runtime::tests::ownership::alias](../../../src/runtime/tests/ownership/alias.rs).
