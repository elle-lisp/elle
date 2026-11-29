# Fibers in leek

<!-- audited: 2026-11-29 -->

A design, not yet built: leek runs each fiber on a stack of its own, and a fiber value's region owns what its fiber owns.

[The ownership rules](../../docs/spec/ownership.md) state the Fiber value,
Fiber body, Fiber result and Raise rules, and
[moves](../../docs/spec/moves.md) the Moves of a crossing.
[Leek](overview.md) holds one stack today, and stops at each kind and native
this document names.

## The run

A run is a tree of fibers. The first fiber runs the entry function, and one
fiber runs at a time. Each fiber holds a stack of frames, a mask and a status:

| Status | Meaning |
|--------|---------|
| `:new` | made, and never resumed |
| `:alive` | running, or waiting for a child it resumed |
| `:paused` | parked at an emit or a raise that its mask caught |
| `:dead` | its body returned |

[leek.lisp](leek.lisp) alone holds the stacks and changes the running fiber. A
rule asks for the change with an effect, as [the rules](rules.md) say of a
call and a Return. Fibers add two effects:

| `:effect` | Who answers it | What the run does |
|-----------|----------------|-------------------|
| `:resume` | a Call of `fiber/resume` | makes the child the running fiber |
| `:emit` | an Emit, and each step that raises | parks the fiber, and runs its parent on |

## The fiber value

A fiber value is a region of shape `:fiber`. Its items are its closure and its
payload, and the region holds the fiber: the stack, the mask and the status.
A fiber value that is not freed reaches its items, each register of each frame
on its stack, and the closure each of those frames runs. So the roots stay the
stack of the first fiber, and a parked frame is reached through its fiber
value.

The heap holds the running fiber as the number of its fiber value's region,
or nil for the first fiber. Each rule of the model that says "the fiber" reads
that number:

| Rule | With fibers |
|------|-------------|
| a step that makes a value | gives the region to the running fiber |
| `move v into c` | refused unless the running fiber owns `v` |
| `move v` | gives `v` to the running fiber |
| a free of a fiber value | frees each region its fiber owns, as the chain of owners already says |

A `move v` of the payload that a fiber value holds writes nil over the
payload, then gives `v` to the running fiber.

## The natives of a fiber

A host native would run a host fiber, so leek runs each of these by a rule of
its own, chosen by the native's name. Leek does not read their `:spec`.

| Native | What leek does |
|--------|----------------|
| `fiber/new` | makes a fiber value over its closure and its mask, with the status `:new`. A closure that is no closure of the unit stops leek with `:no-rule` |
| `fiber/resume` | answers `:resume` for a fiber that is `:new` or `:paused`, and stops with `:bad-operand` for any other |
| `fiber/value` | writes the payload |
| `fiber/status` | writes the status |

A resume of a `:new` fiber pushes the frame of its closure's function, and
writes its value nowhere. A resume of a `:paused` fiber writes its value where
the fiber parked, as the next section says, and runs the fiber on. The Call
that resumed the child writes the child's payload into its own `:dst` when
the child parks or dies.

Any other native that is handed a fiber value, alone or inside an argument,
stops leek with `:no-rule`, as one handed a closure does
([the overview](overview.md)).

## An emit, a return and a raise

An Emit reads its `:value`, writes it over the payload, and parks its fiber at
the block `:resume-label`. The resume writes its value into that block's one
parameter. A Return of the frame at the bottom of a child's stack writes its
value over the payload, sets the status `:dead`, and sweeps as any Return does.

A step raises where the subject's own code is in error: a rule applied to a
value its kind does not take, a Pop of an empty array, a MatchFail, and a
native that raises. The step makes one region for the error value, gives it
to the running fiber, and emits it as `:error`. The fiber parks at that step,
and a resume writes its value into the step's `:dst`. A unit that is not
well formed still stops leek with `:bad-operand`: a refused Move, a call with
the wrong number of arguments, a MakeClosure that names no function.

The error value of a native or of a kind is a region of shape `:leaf`
([kinds](kinds.md)), so a read inside it stops leek as any nested value does.

A fiber's mask is the set of signals its parent catches. An emit of a signal
that the mask does not hold stops leek with `:no-rule`, because no rule says
what holds a payload that passes a fiber. An emit of the first fiber ends the
run. Leek then answers `:signal` and `:payload` where it answers `:result`
for a run that returns, and it does not sweep.

## Tests

Each test is a hand-built unit with a twin, as [the overview](overview.md)
says. The planted faults that only a fiber shows:

| Fault | Verdict |
|-------|---------|
| a resume with no `move v into f` before it, and a Release of `v` in each fiber | `:twice` |
| a Release of a fiber value while its payload is read after | `:stale` |
| a child that returns while it holds a region it never freed | `:unreached` at its Return |
| a parent that drops a paused fiber and frees nothing | `:unreached` for the fiber value |

The twin of the last one frees the fiber value, and leek gives no verdict for
the regions the paused fiber held.

## Not designed

- `fiber/abort`, `fiber/cancel`, `fiber/self`, `fiber/parent` and
  `fiber/child`, and the capabilities a `:deny` withholds.
- A signal that passes a fiber whose mask does not catch it.
