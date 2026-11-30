# Leek

<!-- audited: 2026-11-29 -->

Leek runs a unit of the region IR on regions it holds as data, and reports each step where the run breaks a memory invariant.

[The judgment](../../docs/spec/judgment.md) states leek's two invariants and
why leek is the exact judge. [The data form](../../docs/spec/form.md) gives the
unit leek reads, and [the points](../../docs/spec/points.md) numbers its steps.
Leek is written in Elle, as a module whose function answers `{:leek leek}`. It
shares no code with the compiler. `elle leek` waits for a lowering that emits
[the region IR](../../docs/spec/ir.md).

| File | What it holds |
|------|---------------|
| [leek.lisp](leek.lisp) | `leek`: the stack of frames, the run from step to step, each effect, and the answer |
| [frames.lisp](frames.lisp) | A frame: its function's blocks, its registers and its closure, the jump to a block, and the roots of a stack |
| [heap.lisp](heap.lisp) | The regions: making, owning, a Move and a free |
| [reach.lisp](reach.lisp) | What a value reaches, and the check of each invariant |
| [kinds.lisp](kinds.lisp) | The step, the two tables of rules, and the rule of a step's kind |
| [make.lisp](make.lisp) | The rule of each kind that makes a region |
| [read.lisp](read.lisp) | The rule of each kind that reads an argument, a capture, an item of a region or a scrutinee |
| [own.lisp](own.lisp) | The rules of Move, Release, Pop and StoreCaptureCell |
| [plain.lisp](plain.lisp) | The rule of each kind whose result is an immediate |
| [call.lisp](call.lisp) | The rules of Call, of each kind that runs as one, and of Eval |
| [natives.lisp](natives.lisp) | A Call of a native: run on copies of its arguments, and read by its `:spec` |
| [check.lisp](check.lisp) | Whether what a native answered and stored fits its `:spec` |
| [copy.lisp](copy.lisp) | The copy of a value: the host value that a native or an operation reads in its place |
| [flow.lisp](flow.lisp) | The rule of each terminator |
| [plant.lisp](plant.lisp) | The faults a clean unit can hold, and the law over them ([planting](plant.md)) |

[The rules](rules.md) says what a rule is, and what the rule of each kind
does. Two designs are not built: [the kinds leek does not run yet](kinds.md)
and [fibers](fibers.md).

## What it answers

`(leek unit args :fuel n)` runs the entry function of `unit`, its first
function, on `args`: an array of immediates, one for each parameter. A call
without `args` hands the function none. An `args` that is no array is the error
`{:error :leek :reason :bad-arguments}`.

A run takes at most `n` steps, each one instruction or one terminator, and a
run without `:fuel` has no limit. Leek answers a struct:

| Key | Value |
|-----|-------|
| `:result` | the value the entry function returns |
| `:verdicts` | each verdict, in the order the run met them |
| `:regions` | one struct for each region the run made, in the order it made them: `:made` is the point that made the region, and `:freed` the point that freed it, or nil |

A verdict is a struct. Its `:at` is the point where leek met it, and its
`:region` the region it names. A point is `[f p]`: `f` is the function's `:id`,
and `p` the step's point in view order.

| `:verdict` | Where leek gives it | Its other keys |
|------------|---------------------|----------------|
| `:stale` | a step reads a register whose value reaches a freed region, or a capture out of a freed closure | `:reg`, the register, or nil for a capture; `:freed`, the point of the free |
| `:twice` | a free reaches a region that is already freed | `:freed`, the point of the first free |
| `:unreached` | a region that nothing reaches is not freed | `:made`, the point of the step that made the region |

Leek stops with the error `{:error :leek :reason reason :kind kind :at point}`
where the run has no meaning past a step, so the error is not a verdict. The
error of a Call also names its native as `:native`.

| `:reason` | Where leek stops |
|-----------|------------------|
| `:no-rule` | a kind with no rule, or a step that leek cannot run, as [the rules](rules.md), the closures and the natives below say |
| `:bad-operand` | a step that applies its kind to a value the kind does not take, or a native or an operation that raises an error |
| `:no-spec` | a Call to a native that declares no `:spec` |
| `:bad-spec` | a Call to a native whose call does not fit its `:spec` |
| `:fuel` | the step after the last one that `:fuel` allows |

## The model

Each step that allocates makes one region, and that region holds the one value
the step makes: an array, a mutable array, a pair, a closure, a cell or a
leaf. A leaf is one host value that holds no heap value: a string or bytes. A
pointer is `[:heap n]`, where `n` numbers the regions in the order the run
makes them. No immediate is an array, so no pointer reads as an immediate.

Each region has an owner: the fiber, the region of a container, or the outside
([the memory model](../../docs/spec/memory.md)). A step that makes a value
gives its region to the fiber. Only a Move changes an owner
([moves](../../docs/spec/moves.md)). A step that makes a container, or stores
into one, writes a pointer to each value it puts there and moves nothing. A
Move of a form that the moves document refuses stops leek with `:bad-operand`,
so no chain of owners is a cycle.

A heap constant belongs to no fiber of the run, so the outside owns its
region. The first ValueConst that loads a constant makes that region, and each
later load of the constant writes the same pointer. Leek knows a constant by
`%identical?`, so two constants that hold equal values have two regions. A
Move or a Release of a value whose region the outside owns stops leek with
`:bad-operand`, because the running fiber does not own that region. No step
frees such a region, and the sweep gives no `:unreached` for one.

A free frees the region it names, and every region whose chain of owners
reaches that region. A Release frees the region its value's pointer names, and
a Release of an immediate frees nothing.

A value reaches the region its pointer names. A region that is not freed
reaches each region its value holds a pointer to, and a closure reaches each of
its captures. A freed region reaches no further.

## The invariants

Leek checks the first invariant at each read of a register. A step that reads
a register whose value reaches a freed region draws `:stale`, at that step. A
Release and a jump's arguments give no use ([the points](../../docs/spec/points.md)),
so neither draws one.

For the second invariant, the roots are the registers of each frame on the
stack, and the closure each frame runs. A region is reached when a root's value
reaches it. Leek checks after each step that writes over a pointer in a
register, or takes one out of a region's value. Each region that is neither
freed nor reached draws `:unreached` once.

Leek also checks where a frame ends: at a Return, and at a TailCall that enters
a closure. A callee's Return has the result and the frames below it as the
roots, and the entry function's Return has the result alone. A TailCall has
the frames left on the stack.

## The closures

A frame holds the registers of one run of a function, and the closure that
run belongs to. The entry function runs in the first frame, which holds no
closure.

A MakeClosure's `:closure-id` names the function of the unit whose `:id` it is.
A MakeClosure that names no function, or that has a number of captures other
than the length of that function's `:captures`, stops leek with
`:bad-operand`. The closure's region holds a pointer to each capture, and owns
a capture only once a Move moves it there.

A Call reads its callee, then each argument. A callee that points to a closure
runs the closure's function in a new frame, on the values of `:args`. A number
of arguments other than that function's `:params` stops leek with
`:bad-operand`. A callee that is no closure and no native stops leek with
`:no-rule`.

A constant that is a closure of the host has no region: its ValueConst writes
the closure itself. A Call of one stops leek with `:no-rule`, as any callee
that points to no closure does, because the unit holds no function for it.

A LoadCaptureRaw reads its closure. Where the closure's region is freed, it
draws `:stale`, with no register. A LoadCaptureRaw at an index past the
capture count reads a local slot ([refused](../../docs/spec/refused.md)), and
stops leek with `:no-rule`. A LoadCaptureRaw or a LoadSelf in a frame that
holds no closure stops leek with `:no-rule`.

A Return ends its frame. A callee's Return writes its value into the `:dst`
of the Call that made the frame, and the frame below runs on from the step
after that Call. The entry function's Return ends the run. A TailCall that
enters a closure ends its own frame first, so the callee's Return writes where
a Return of the TailCall's frame would have written. A TailCall to a native
runs as a Call to it, and its frame runs on.

## The natives

Leek reads the native's `:spec` from a table of natives in the form of
`compile/primitives` ([the data form](../../docs/spec/form.md)). The module's
function takes that table, and reads `compile/primitives` itself where its
caller hands it none. A native that declares no `:spec` stops leek with
`:no-spec`. A `:spec` with a crossing or a resumed parameter, or a payload
result, stops leek with `:no-rule`, because leek holds no fiber.

Leek calls the native itself, on a copy of each argument that points to a
region. A native may read inside its argument, so the copy of a region holds
the copy of each region its items point to. The copy of a leaf is the host
value its region holds. One call makes one copy for each region, so two paths
to a region reach one copy. Leek records the copy of a mutable array before it
fills that copy, so a cycle ends. Leek copies a freed region as it stands,
because the read of the argument has drawn `:stale`.

An argument stops leek with `:no-rule` where it is a closure, or where its
copy would hold one at any depth. A closure here is a pointer to a closure's
region, or a closure of the host, and the native would run it outside leek. A
pointer to a cell stops leek the same way, because no host value stands for a
cell. A native that raises an error stops leek with `:bad-operand`.

After the call, leek names each host value the native answered or stored. An
immediate is itself. A copy is the pointer to its region. Leek knows a copy by
`%identical?`, so two regions that hold equal values read back as two. Any
other heap value is new: the native made it.

Leek stops with `:bad-spec` where the call does not fit the `:spec`:

| The `:spec` says | The call fits when |
|------------------|--------------------|
| an immediate result | the result is an immediate |
| a fresh result | the result is new, and mutable exactly where `:mutable` says so; each copy it holds is reached from an argument at a `:returned` or a `[:stored :result]` parameter |
| `[:itself i]` | the result is argument `i` |
| an alias | the result is an immediate, or a copy reached from an argument at a `:returned` parameter |
| no parameter stored into `[:param j]` | the copy of argument `j` holds what it held before the call |
| a parameter stored into `[:param j]` | the copy of argument `j` lost no item, and each item it gained is an immediate, or a copy reached from that parameter's argument |

Here an argument reaches each region whose copy its own copy holds at any
depth, a freed region included. A native that takes an element out of an
argument fails the last row, because a `:spec` cannot say a removal yet. The
check proves a `:spec` wrong on the arguments of one call, and proves none
right.

Leek keeps of a call that fits what its `:spec` says:

| The `:spec` says | What leek does |
|------------------|----------------|
| a parameter stored into `[:param j]` | writes the copy of argument `j` back into its region, and moves nothing |
| a fresh result | makes a region that holds the native's result, and gives it to the fiber |
| `[:itself i]` | writes argument `i` |
| an alias or an immediate result | writes the native's result |

A new value inside a fresh result stops leek with `:no-rule`, because a region
holds one value: `(list 1 2)` makes two pairs.

## Tests

Leek's tests are language tests: files named `leek-*.lisp` at the top of
[tests/lang](../../tests/lang/overview.md). Each runs a hand-built unit, built
with the helpers of [the points](../../docs/spec/points.md), and reads no
implementation artifact. Each planted fault has a twin that places the free
where the fault does not arise, and leek gives the twin no verdict. The twins
stand in one helper, where the law of [planting](plant.md) reads them.

[leek-declared.lisp](../../tests/lang/leek-declared.lisp) runs each native
that declares a `:spec`, but for the natives of a fiber. It fails for a
declared native it holds no unit for, so a new declaration meets the check in
the change that adds it.

[The kind test](../../tests/impl/leek-lowered.lisp) holds each kind that
`compile/kinds` names to one of three lists: the keys of the two tables, the
kinds that [refused](../../docs/spec/refused.md) refuses whatever their fields,
and the kinds that wait for a design to be built. The test names each kind that
waits, and fails where one of them has a rule. It is an implementation test,
because it reads the lowerer's own list of kinds.
