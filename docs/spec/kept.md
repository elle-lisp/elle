# Reads out of a kept container

<!-- audited: 2026-11-30 -->

Hand-built units in which a loop reads out of a container, each checked against the Made again while live rule.

[Made again while live](again.md) states the rule, and its module holds
`again`, which each unit below reads. [Borrowing](borrowing.md) holds
`classed`, which makes `out` a borrowing container in each unit that builds
one, so `out` keeps each value it borrows live.

A filter that reads each element out of a parameter, as `fl` does, is not
refused, and neither is a list reversal that walks down its list, as `rw` does.
In `nr`, the container `r` is read out of a parameter, so no read is refused.

In `wf` a jump hands `ys` a new array, in `rp` a removal makes `s`, and in `nm`
a read takes `r` out of the `m` each pass makes. Each refuses its read of `h`.
