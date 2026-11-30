# A raise in leek

<!-- audited: 2026-11-29 -->

A design, not yet built: a step that raises makes an error value, and emits it from its fiber as `:error`.

[The ownership rules](../../docs/spec/ownership.md) state the Raise rule.
[Leek](overview.md) runs fibers today, and stops with `:bad-operand` at each
step this document says raises.

## The raise

A step raises where the subject's own code is in error: a rule applied to a
value its kind does not take, a Pop of an empty array, a MatchFail, and a
native that raises. The step makes one region for the error value, gives it
to the running fiber, and emits it as `:error`, as an Emit does
([the rules](rules.md)). The fiber parks at that step, and a resume writes its
value into the step's `:dst`. A unit that is not well formed still stops leek
with `:bad-operand`: a refused Move, a call with the wrong number of
arguments, a MakeClosure that names no function.

The error value of a native or of a kind is a region of shape `:leaf`
([kinds](kinds.md)), so a read inside it stops leek as any nested value does.

## Not designed

- `fiber/abort`, `fiber/cancel`, `fiber/self`, `fiber/parent` and
  `fiber/child`, and the capabilities a `:deny` withholds.
- A signal that passes a fiber whose mask does not catch it.
