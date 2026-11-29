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
| [read.lisp](read.lisp) | The rule of each kind that reads an argument, an element, a capture or a cell |
| [own.lisp](own.lisp) | The rules of Move, Release, Pop and StoreCaptureCell |
| [plain.lisp](plain.lisp) | The rule of each kind whose result is an immediate |
| [call.lisp](call.lisp) | The rules of Call and TailCall |
| [natives.lisp](natives.lisp) | A Call of a native: run on copies of its arguments, and read by its `:spec` |
| [flow.lisp](flow.lisp) | The rule of each terminator |
| [plant.lisp](plant.lisp) | The faults a clean unit can hold, and the law over them ([planting](plant.md)) |

Three designs are not built: [the kinds leek does not run yet](kinds.md),
[the check of a native](natives.md) and [fibers](fibers.md).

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
| `:no-rule` | a kind with no rule below, or a Call that leek cannot run, as the natives and the closures below say |
| `:bad-operand` | a step that applies its kind to a value the kind does not take, or a native that raises an error |
| `:no-spec` | a Call to a native that declares no `:spec` |
| `:fuel` | the step after the last one that `:fuel` allows |

## The model

Each step that allocates makes one region, and that region holds the one value
the step makes: an array, a mutable array, a pair, a closure or a cell. A
pointer is `[:heap n]`, where `n` numbers the regions in the order the run
makes them. No immediate is an array, so no pointer reads as an immediate.

Each region has an owner: the fiber, or the region of a container
([the memory model](../../docs/spec/memory.md)). A step that makes a value
gives its region to the fiber. Only a Move changes an owner
([moves](../../docs/spec/moves.md)). A step that makes a container, or stores
into one, writes a pointer to each value it puts there and moves nothing. A
Move of a form that the moves document refuses stops leek with `:bad-operand`,
so no chain of owners is a cycle.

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

## The rules

A rule is a function of a step. Each module of rules answers a struct from
each kind it runs to that kind's rule. [kinds.lisp](kinds.lisp) joins those
structs into two tables: one for an instruction, and one for a terminator.

A step whose kind has no entry in the table of its place stops leek with
`:no-rule`. So a Return among a block's instructions has no rule, and neither
has an instruction in a terminator's place. A kind that two modules name stops
the load of leek with the error `{:error :leek :reason :two-rules :kind kind}`.

A step is a struct that leek builds once for each instruction and each
terminator it runs:

| Key | Value |
|-----|-------|
| `:node`, `:kind`, `:at` | the instruction or the terminator, its kind and its point |
| `:heap`, `:frame` | the regions, and the frame the step runs on |
| `:use` | reads the register a field of the node names, under the first invariant |
| `:uses` | reads each register a field of the node lists, in order |
| `:write` | writes the node's `:dst` |
| `:shaped` | reads as `:use` does; a value of no shape in the set it takes stops leek with `:bad-operand` |
| `:stop` | stops leek at this step with a reason |

Only [leek.lisp](leek.lisp) holds the stack. A rule answers nil, or an effect:
a struct that asks the run for a change to the stack.

| `:effect` | Who answers it | What the run does |
|-----------|----------------|-------------------|
| `:enter` | a Call or a TailCall of a closure | pushes the callee's frame |
| `:return` | a Return | ends the frame with the effect's `:value` |

## The kinds

Each register the kinds below read is a read under the first invariant, but
for a Release's value and a jump's arguments.

| Kind | What leek does |
|------|----------------|
| Param | writes argument `:index` of its frame into `:dst` |
| Const | writes `:value` into `:dst` |
| ValueConst | writes `:value`, a native, into `:dst`; any other value stops leek with `:bad-operand` |
| MakeArrayMut | makes a region whose value is a mutable array of `:elements`, and writes its pointer into `:dst` |
| List | makes a region whose value is a pair of `:head` and `:tail`, and writes its pointer into `:dst` |
| MakeClosure | makes a region whose value is a closure over `:captures`, as the closures below say, and writes its pointer into `:dst` |
| MakeCaptureCell | makes a region whose value is a cell that holds `:value`, and writes its pointer into `:dst` |
| LoadCaptureRaw | writes capture `:index` of the frame's closure into `:dst` |
| LoadSelf | writes the pointer to the frame's closure into `:dst` |
| First, Rest | writes the head or the tail of the pair `:pair` points to into `:dst` |
| LoadCaptureCell | writes the value of the cell `:cell` points to into `:dst` |
| Length | writes the number of elements of the array or mutable array `:src` points to into `:dst` |
| Pop | takes the last element out of the mutable array `:src` points to, and writes it into `:dst`; the element keeps its owner until a Move. An array with no element stops leek with `:bad-operand` |
| StoreCaptureCell | writes `:value` over the value of the cell `:cell` points to; the old value keeps its owner until a Move |
| Call | runs the native in `:func` on `:args`, as the natives below say, or the closure, as the closures below say, and writes its result into `:dst` |
| TailCall | runs as a Call, but its frame ends where it enters a closure |
| Move | makes the region of `:into` the owner of the region `:value` points to, or gives that region to the fiber where the Move has no `:into` |
| Release | frees, as the model says |
| Jump | writes each of `:args` into the target block's parameter at its position, then runs that block |
| Branch | runs `:then-label` with `:then-args` where `:cond` is neither nil nor false, and `:else-label` with `:else-args` otherwise, as a Jump does |
| Return | ends the frame with `:value` |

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

Leek reads the native's `:spec` from `compile/primitives`
([the data form](../../docs/spec/form.md)), and a native that declares none
stops leek with `:no-spec`. A `:spec` with a crossing or a resumed parameter,
or a payload result, stops leek with `:no-rule`, because leek holds no fiber.
An argument that points to a closure stops leek with `:no-rule`, because the
native would run the closure outside leek. An argument that points to a cell
stops leek with `:no-rule` too, because no host value stands for a cell.

Leek calls the native itself, on a copy of each argument that points to a
region. A copy holds the items of the region's value, and each pointer among
them stays a pointer. Two arguments that point to one region share one copy.
A native that raises an error stops leek with `:bad-operand`.

The `:spec` says what leek keeps of the call:

| The `:spec` says | What leek does |
|------------------|----------------|
| a parameter stored into `[:param j]` | writes the copy of argument `j` back into its region, and moves nothing |
| a fresh result | makes a region that holds the native's result, and gives it to the fiber |
| `[:itself i]` | writes argument `i` |
| an alias or an immediate result | writes the native's result |

A copy inside what leek keeps reads as the pointer to its region. A heap value
that the native made inside its result stops leek with `:no-rule`, because a
region holds one value: `(list 1 2)` makes two pairs. Leek keeps nothing else
of a copy, so a native that writes to an argument its `:spec` names no place
for writes to nothing leek reads.

## Tests

Leek's tests are language tests: files named `leek-*.lisp` at the top of
[tests/lang](../../tests/lang/overview.md). Each runs a hand-built unit, built
with the helpers of [the points](../../docs/spec/points.md), and reads no
implementation artifact. Each planted fault has a twin that places the free
where the fault does not arise, and leek gives the twin no verdict. The twins
stand in one helper, where the law of [planting](plant.md) reads them.
