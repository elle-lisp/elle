# The rules of leek

<!-- audited: 2026-12-14 -->

What a rule of leek is, the step it runs on, the effect it answers, and what the rule of each kind does.

[Leek](overview.md) says what a run answers, and holds the model, the
invariants and the closures that the rules below name.
[Natives](natives.md) says how leek runs a Call of a native.

## A rule

A rule is a function of a step. Each module of rules answers a struct from
each kind it runs to that kind's rule. [kinds.lisp](kinds.lisp) joins those
structs into two tables: one for an instruction, and one for a terminator.
Its module answers them as `:rules` and `:ends`.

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
| `:shaped` | reads as `:use` does; a value of no shape in the set it takes raises, and stops leek with `:bad-operand` where the value or the set is a cell |
| `:raise` | raises at this step, with an error value where the host gave one |
| `:stop` | stops leek at this step with a reason |

Only [leek.lisp](leek.lisp) holds the stacks. A rule answers nil, or an effect:
a struct that asks the run for a change to the stack.

| `:effect` | Who answers it | What the run does |
|-----------|----------------|-------------------|
| `:enter` | a Call or a TailCall of a closure | pushes the callee's frame |
| `:return` | a Return | ends the frame with the effect's `:value` |
| `:resume` | a Call of `fiber/resume` | makes the child the running fiber, with the effect's `:value` |
| `:emit` | an Emit | parks the fiber with the effect's `:value`, and runs its parent on, or ends the run for the first fiber |

A rule that raises leaves through `:raise`, and answers no effect. The run
then makes the error value and emits it, as [fibers](fibers.md) says.

## The kinds

Each register the kinds below read is a read under the first invariant, but
for a Release's value and a jump's arguments. Where a row names the shape of
the value a kind reads, any other value raises. A cell there stops leek with
`:bad-operand`, and so does any other value where the row names a cell. An
`:index` that is no integer stops leek with `:bad-operand`.

| Kind | What leek does |
|------|----------------|
| Param | writes argument `:index` of its frame into `:dst` |
| Const | writes `:value` into `:dst` |
| ValueConst | writes `:value` into `:dst` where it is an immediate, a native or a closure of the host; for any other heap value, writes the pointer to the constant's region, which the outside owns |
| MaterializeConst | makes a region that holds a fresh copy of `:template`, and writes its pointer into `:dst` |
| MakeArrayMut | makes a region whose value is a mutable array of `:elements`, and writes its pointer into `:dst` |
| List | makes a region whose value is a pair of `:head` and `:tail`, and writes its pointer into `:dst` |
| MakeClosure | makes a region whose value is a closure over `:captures`, and writes its pointer into `:dst` |
| MakeCaptureCell | makes a region whose value is a cell that holds `:value`, and writes its pointer into `:dst` |
| ArraySliceFrom | makes a region whose value is an array of the elements from `:index` on of the array `:src` points to, each pointer kept, and writes its pointer into `:dst`; a mutable array raises |
| LoadCaptureRaw | writes capture `:index` of the frame's closure into `:dst` |
| LoadSelf | writes the pointer to the frame's closure into `:dst` |
| First, Rest | writes the head or the tail of the pair `:pair` points to into `:dst` |
| FirstOrNil, RestOrNil | writes the head or the tail of the pair `:src` points to into `:dst`; for a value that is no pair, a FirstOrNil writes nil and a RestOrNil the empty list |
| ArrayMutRefOrNil | writes element `:index` of the array or mutable array `:src` points to into `:dst`, or nil for a value that is no array or that holds no such element |
| FirstDestructure, RestDestructure, ArrayMutRefDestructure | writes as the OrNil kind of its name does where the value holds the element, and raises where it holds none |
| StructGetOrNil | writes the value of `:key` in the struct `:src` points to into `:dst`, or nil where the struct holds no such key or the value is no struct |
| StructGetDestructure | writes as a StructGetOrNil does where the struct holds `:key`, and raises otherwise |
| StructHasKey | writes whether the struct `:src` points to holds `:key` into `:dst`, a key whose value is nil included, and false for a value that is no struct |
| StructRest | makes a region whose value is a struct of each key of the struct `:src` points to that `:exclude-keys` does not name, each pointer kept, and writes its pointer into `:dst`; a value that is no struct gives a struct of no key |
| LoadCaptureCell | writes the value of the cell `:cell` points to into `:dst` |
| SyntaxView | writes `:src` into `:dst`, because leek holds no syntax object and any other value is its own view |
| MatchFail | reads `:src`, and raises |
| Length | writes the number of elements of the array or mutable array `:src` points to into `:dst` |
| ArrayMutLen | writes as a Length does, and writes 0 for a value that is no array |
| BinOp, Compare | writes what the operation of `:op` gives for `:lhs` and `:rhs` into `:dst` |
| UnaryOp, Convert | writes what the operation of `:op` gives for `:src` into `:dst` |
| Identical | writes whether `:lhs` and `:rhs` hold one immediate, or point to one region, into `:dst` |
| TypeOf | writes the keyword of the type of `:src` into `:dst` |
| a type check | writes whether `:src` is of the type the check names into `:dst` |
| Has | writes what the host's `%has?` answers for `:obj` and `:key` into `:dst` |
| CheckSignalBound | reads `:src`, and checks nothing |
| Pop | takes the last element out of the mutable array `:src` points to, and writes it into `:dst`; the element keeps its owner until a Move. An array with no element raises |
| StoreCaptureCell | writes `:value` over the value of the cell `:cell` points to, and the old value into `:out` where the node names one; the old value keeps its owner until a Move |
| Call | runs the native or the closure in `:func` on `:args`, and writes its result into `:dst`; a native of a fiber runs by a rule of its own ([natives](natives.md)) |
| TailCall | runs as a Call, but its frame ends where it enters a closure |
| SuspendingCall | runs as a Call |
| Eval | stops leek with `:no-rule`, because leek holds no compiler |
| Freeze | runs as a Call of the native `%freeze` on `:src` |
| Thaw | runs as a Call of the native `%thaw` on `:src` |
| ArrayMutPush | runs as a Call of the native `%push-array-mut` on `:array` and `:value` |
| Move | makes the region of `:into` the owner of the region `:value` points to, or gives that region to the fiber where the Move has no `:into` |
| Release | frees, as the model says |
| Jump | writes each of `:args` into the target block's parameter at its position, then runs that block |
| Branch | runs `:then-label` with `:then-args` where `:cond` is neither nil nor false, and `:else-label` with `:else-args` otherwise, as a Jump does |
| Return | ends the frame with `:value` |
| Emit | reads `:value`, and parks its fiber at `:resume-label`, as [fibers](fibers.md) says |
| Unreachable | stops leek with `:bad-operand` |

## The templates

A MaterializeConst reads no register. Its `:template` decides the value its
region holds:

| `:template` | The value of the region |
|-------------|-------------------------|
| a string whose copy is no inline string, or bytes | a leaf: a copy of the template that no other region holds |
| an array of immediates | an array of those elements |
| a pair of two immediates, as the list `(1)` | a pair of the two |
| a string of 8 bytes or fewer that the host holds on the heap, as `with-traits` makes | none: leek stops with `:no-rule`, because its copy is an inline string, which no region can hold |
| any other heap value | none: leek stops with `:no-rule`, because the template holds a second heap value, or a value leek has no shape for |
| an immediate, an inline string included | none: leek stops with `:bad-operand` |

The first ValueConst of a heap constant reads the constant as a template, by
the rows above. So the region of a constant holds a copy of it, and a constant
that the table gives no value stops leek with `:no-rule`.

## The operations

| Kind | Each `:op` it takes |
|------|---------------------|
| BinOp | `:add`, `:sub`, `:mul`, `:div`, `:rem`, `:bit-and`, `:bit-or`, `:bit-xor`, `:shl`, `:shr` |
| UnaryOp | `:neg`, `:not`, `:bit-not` |
| Convert | `:int-to-float`, `:float-to-int` |
| Compare | `:eq`, `:ne`, `:lt`, `:le`, `:gt`, `:ge` |

Leek runs the host's intrinsic of the same name on the operands, as `%add` for
`:add` ([intrinsics](../../docs/intrinsics.md)). These have another name:
`:neg` runs `%sub` on its one operand, `:int-to-float` runs `%float`, and
`:float-to-int` runs `%int`. Leek reads no `:proof`.

The intrinsic reads an operand that points to a region as the copy of that
region, which leek makes as it does for the argument of a native
([natives](natives.md)). So an `:eq` of two regions answers whether they
hold equal values, at any depth.

| The step holds | What leek does |
|----------------|----------------|
| an `:op` its kind does not take | stops with `:bad-operand` |
| an operand that has no copy, as a pointer to a closure | stops with `:no-rule` |
| operands the intrinsic raises an error for, as a division by zero or the sum of two arrays | raises the intrinsic's error |

## The types

A TypeOf, a type check and an ArrayMutLen read an immediate or a closure of
the host as the host value it is. So a native has the type `:native-fn` and is
no closure, and a closure of the host has the type `:closure`. They read a
pointer by the shape of its region:

| Shape | Its type | The type check that is true for it |
|-------|----------|------------------------------------|
| `:array` | `:array` | IsArray |
| `:array-mut` | `:@array` | IsArrayMut |
| `:pair` | `:list` | IsPair |
| `:struct` | `:struct` | IsStruct |
| `:struct-mut` | `:@struct` | IsStructMut |
| `:set` | `:set` | IsSet |
| `:set-mut` | `:@set` | IsSetMut |
| `:closure` | `:closure` | IsClosure |
| `:fiber` | `:fiber` | IsFiber |
| `:leaf` | the type of its host value | IsString for a string, IsBytes for bytes, each mutable or not, and IsStruct for the error value of a raise |
| `:cell` | none | none: each of those kinds stops leek with `:bad-operand` at a cell |

IsNil, IsEmpty, IsBool, IsInt, IsFloat, IsKeyword and IsSymbolCheck are each
true for one kind of immediate, and IsEmpty for the empty list alone.
IsBox is false for every value leek holds.

## A Has

A Has reads `:obj`, then `:key`, and hands them to `%has?` as an operation
hands its operands to an intrinsic. So a Has of two strings answers whether
the first holds the second, and a Has of a struct, mutable or not, whether it
holds the key.

| The step holds | What leek does |
|----------------|----------------|
| an operand that has no copy, as a pointer to a closure | stops with `:no-rule` |
| operands `%has?` raises an error for, as an `:obj` that is an array or a key that is no string | raises the error of `%has?` |

## A struct's keys

A StructGetOrNil, a StructGetDestructure, a StructHasKey and a StructRest
read `:src` as a struct where it points to a region of shape `:struct` or
`:struct-mut`, or to a leaf whose host value is a struct, as the error value
of a raise. A StructRest makes a struct, and never a mutable struct, as the VM
does. A leaf's key or value that is a heap value has no region, so leek writes
and keeps it nowhere. Any other value is no struct to these kinds, but for a
cell.

| The step holds | What leek does |
|----------------|----------------|
| a `:src` that points to a cell | stops with `:bad-operand` |
| a `:key` that is no keyword or symbol, or an `:exclude-keys` that is no array of keywords and symbols | stops with `:bad-operand` |
| a StructGetOrNil or a StructGetDestructure whose leaf holds a heap value at `:key` | stops with `:no-rule` |
| a StructRest that keeps a heap key or a heap value of a leaf | stops with `:no-rule` |
