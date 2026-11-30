# A call through a value, in Datalog

<!-- audited: 2026-11-30 -->

How a call through a closure value lends each argument and passes no owner, as Datalog that runs on proof.

[The region IR](ir.md) says which instance a closure value is.
[Sink](sink.md) and [Owner not passed](owner.md) each read `lends(f, i)`,
which holds only where `f` names a function whose parameters the rules read. A
value names no function, so a call through one sinks nothing and passes no
owner, and no clause of its own is needed. The caller then releases what it
passes. A call to a parameter is a target ([signatures](signature.md)), so the
facts here say only what the call lends.

In `ap`, the call at step 1 calls the parameter `g`, and it is the last use of
`a`. `g` is the instance that takes no parameter sunk, so the call lends `a`,
and `ap` releases `a` on the edge after the call. In `ap2`, the call lends `h`,
read out of `xs`, at the last use of `xs`. The call passes no owner, so `ap2`
releases `xs` on the edge after the call.
