# Bytecode

<!-- audited: 2026-12-20 -->

The bytecode instruction set is a `repr(u8)` enum. Operands follow
instructions inline in the bytecode stream.

## Instruction categories

### Stack operations
```text
LoadConst idx      push constant from pool
LoadLocal idx      push local variable
StoreLocal idx     store top of stack into a local, leaving it there
Dup                duplicate top of stack
Pop                discard top of stack
```

### Control flow
```text
Call argc rid moves                               call function with argc arguments
TailCall argc rid defer arena stash mints moves   tail call (replaces the frame)
Return                                            return top of stack
Jump offset                                       unconditional jump
JumpIfFalse offset                                branch if top is falsy
```
`argc` is a u16 and `rid` the u32 slot of the call's result region. `defer`
is a byte that asks the new activation to release the callee closure's region.
`CallChecked` and `TailCallChecked` carry the same operands.

The operands `arena`, `stash`, `mints` and `moves` are lists, each a count
byte then one entry per item. `arena` holds the u32 slot of each merged arena
the new activation adopts ([cycletail.md](region/cycletail.md)). `stash`
holds a u16 stash slot per borrowed argument ([signalexit.md](region/signalexit.md)).
`moves` and `mints` hold a u8 argument position and a u16 slot per entry: the
moves a call offers, and the late mints a tail call makes. A tail call's
`moves` are offers to a native callee alone ([handoff.md](region/handoff.md)).
A call with no entry costs the one zero byte.

### Arithmetic
```text
Add, Sub, Mul, Div              generic arithmetic (any numeric type)
Rem                             remainder
AddInt, SubInt, MulInt, DivInt  integer-specialized arithmetic
```
The integer-only forms read both operands as integers and never test a tag.
The emitter picks one when the LIR instruction carries a proof that its
operands are integers, and the polymorphic form otherwise
([ops.rs](../../src/lir/emit/instr/ops.rs)). The proof comes from the front end's
intrinsic operand contract; [impl/lir.md](lir.md) has the mechanism.

Only these four specialize. A proven `Rem` still emits the polymorphic
`Rem`, and the bitwise opcodes have no polymorphic form to choose between.

There is no negation instruction, and no modulo instruction. The emitter
lowers unary minus to a `Mul` by the constant `-1`.

### Comparison
```text
Eq                 structural equality
Lt, Gt, Le, Ge     ordering comparisons
```

### Type checks
```text
IsNil              test for nil
IsSymbol           test for symbol
IsArray            test for array
```

### Collections
```text
Pair rid            construct a pair in region rid from two stack values
EmptyList           push the empty list
First, Rest         pair accessors
MakeArrayMut rid n  construct an @array in region rid from n stack values
ArrayMutLen         @array length
StructRest count    copy a struct minus count excluded keys
```
`MakeArrayMut` is the only instruction that builds an array from stack values,
and no instruction builds a struct from them. An immutable array or struct
reaches the stack from `MaterializeConst`, which materializes a literal into a
fresh region, or from `IntrFreeze`, which copies a mutable collection.

### Fiber operations
```text
Emit bits          emit a signal; the value comes off the stack
```
`Emit` is the one instruction that raises a signal of its own; a call suspends
only when its callee does. The operand selects the signal: `(emit :yield v)`
emits `SIG_YIELD`, and `(emit :io v)` emits `SIG_IO`. [impl/vm.md](vm.md) says
how the VM parks the fiber.

### Self-reference
```text
LoadSelf           push the currently-executing closure (no operand)
```
`LoadSelf` is the value path for a closure that references itself — passed to a
higher-order call, returned, or stored, then invoked. It reads the runtime's
per-activation executing-closure register, so a value-position self-reference
resolves to the closure itself with no capture-slot operand
([impl/lir.md](lir.md)).

### Regions
```text
IncrefRegion rid   increment region rid's reference count
DecrefRegion rid   decrement region rid; free pages when RC hits 0
```
The other region instructions name the region through a value instead of a
slot, adopt one region into another's subtree, or free a co-owned group;
each one's doc comment in
[instruction.rs](../../src/compiler/bytecode/instruction.rs) says what it does.
[regions](../regions.md) holds the model.

## What a compile hands out

`Bytecode` is the emitter's working buffer: the instruction bytes, the
constant pool, the location map, the region tables, and the headers of the
lambdas its `MakeClosure` instructions index. The emitter writes each finished
buffer into a code payload in its compile unit's code region, and the pipeline
hands out the unit, a `CodeUnit`, rather than the buffer
([region/template.md](region/template.md)). A `MakeClosure` operand is an index
into the payload's child table.

## Encoding

Instructions are encoded as a byte stream. The opcode byte is followed
by zero or more operand bytes (typically u16 or u32 indices). The
`LocationMap` maps bytecode offsets to source locations for error
reporting.

### Signal-bits operands

`SignalBits` is a 64-bit mask, and every bit of it is meaningful in
bytecode: user signals sit in the high half
([the signal protocol](../signals/protocol.md)). An operand of fewer than 64 bits
therefore cannot name a user signal at all.

Two instructions carry such an operand — `Emit` and `CheckSignalBound` —
and both encode it the same way: eight bytes, big-endian, written by
`Bytecode::emit_signal_bits` and read by `VM::read_signal_bits`. Use that
pair rather than an open-coded byte sequence; a hand-written operand is
how a mask silently loses its high half.

## Files

| File | Holds |
|------|-------|
| [bytecode.rs](../../src/compiler/bytecode.rs) | `Bytecode`, encoding, disassembly entry points |
| [instruction.rs](../../src/compiler/bytecode/instruction.rs) | The `Instruction` enum and opcode decoding |
| [disasm.rs](../../src/compiler/bytecode/disasm.rs) | The disassembler |

---

## See also

- [impl/vm.md](vm.md) — VM that executes bytecode
- [impl/lir.md](lir.md) — LIR that bytecode is emitted from
- [impl/jit.md](jit.md) — JIT alternative
- [impl/mlir.md](mlir.md) — MLIR/LLVM tier-2 backend
- [impl/wasm.md](wasm.md) — WebAssembly backend
- [impl/gpu.md](gpu.md) — GPU compute pipeline
