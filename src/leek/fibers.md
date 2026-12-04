# Fibers in leek

<!-- audited: 2026-12-02 -->

How leek runs a tree of fibers: a fiber value, its mask, a resume, an Emit, a raise, and the return of a fiber's body.

[Leek](overview.md) holds the model, the invariants and the closures this
document names. [Natives](natives.md) says what `fiber/new`, `fiber/resume`,
`fiber/value` and `fiber/status` do.
[The ownership rules](../../docs/spec/ownership.md) state the rules of a
crossing and of a raise.

## A fiber

A run is a tree of fibers, and one fiber runs at a time. The first fiber runs
the entry function. Each other fiber belongs to a fiber value: a region of
shape `:fiber`, whose items are its closure and its payload. The region also
holds the fiber's stack of frames, its mask and its status:

| Status | Meaning |
|--------|---------|
| `:new` | made, and never resumed |
| `:alive` | running, or waiting for a child it resumed |
| `:paused` | parked at an Emit or a raise that its mask caught |
| `:dead` | its body returned |

The heap holds the running fiber as the number of its fiber value's region,
or nil for the first fiber. The region of a fiber value owns each region its
fiber owns, so a free of the fiber value frees them. A `move v into c` is
refused unless the running fiber owns `v`. A `move v` of the payload that a
fiber value holds writes nil over the payload, then gives `v` to the running
fiber. A `move v` of a value that a fiber value owns and no longer holds, as
a payload that a later resume replaced, gives `v` to the running fiber, and a
`move v` of the fiber value's closure is refused
([moves](../../docs/spec/moves.md)).

A resume makes the child the running fiber. The child runs until it parks or
its body returns. The Call that resumed it then writes the child's payload
into its `:dst`, and the fiber of that Call runs on.

## The mask

A mask is a keyword or an integer. A keyword mask holds that keyword, and an
integer mask holds each keyword whose bit it sets, by the bit that
`(signals)` gives the keyword. The mask catches an Emit or a raise where it
holds a keyword of the signal. A signal that the mask does not catch stops
leek with `:no-rule` at the step that emits it, because no rule says what
holds a payload that passes a fiber.

## An Emit

An Emit reads its `:value`, writes it over the payload, and parks its fiber at
the block `:resume-label`, with the status `:paused`. The next resume writes
its value into that block's one parameter, or nowhere where the block has
none. An Emit of the first fiber ends the run, and leek does not sweep.

## A raise

A step raises where the unit's code is in error at run time: a kind applied to
a value it does not take, and a native, an operation or a Has that raises.
[The rules](rules.md) and [natives](natives.md) name each step that raises.
The step makes a region of shape `:leaf` for the error value, and gives it to
the fiber. It then emits that value with the signal `|:error|`, as an Emit
does.

| What raises | Its error value |
|-------------|-----------------|
| the host, in a native, an operation, a Has, or the check of a mask | the host's own error |
| a native of a fiber, at a value it refuses | `{:error :leek :kind kind :native name}`, where `name` is the native's name |
| any other step | `{:error :leek :kind kind}`, where `kind` is the step's kind |

A raise parks its fiber after the step that raises, and the next resume
writes its value into the `:dst` of the step that raised. A raise of the first fiber
ends the run, as its Emit does. A unit that is not well formed still stops
leek with `:bad-operand` ([leek](overview.md)).

## A return

A Return of the frame at the bottom of a child's stack writes its value over
the payload, sets the status `:dead`, and sweeps as any Return does.

## Not designed

- `fiber/abort`, `fiber/cancel`, `fiber/self`, `fiber/parent` and
  `fiber/child`, and the capabilities a `:deny` withholds.
- A signal that passes a fiber whose mask does not catch it.
