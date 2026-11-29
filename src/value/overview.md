# value

<!-- audited: 2026-11-30 -->

The runtime value: the 16-byte tagged union, the heap objects it points at, and the closures, fibers and stores around them.

[Values](../../docs/impl/values.md) holds the encoding: the tags, the heap
objects, struct keys, closures, equality and hashing.
[Mutable stores](../../docs/impl/mutable.md) holds where a mutable container
keeps its contents and the seam that guards them. [Traits](../../docs/traits.md)
holds the table each heap value carries, [fibers](../../docs/signals/fibers.md)
the fiber and its parked frames, and
[the code object](../../docs/impl/region/template.md) what the closures of one
definition share.

| Module | Holds |
|--------|-------|
| [repr/](repr/README.md) | `Value`: its tags, constructors, accessors, equality, hashing and order |
| [heap.rs](heap.rs) | `HeapObject`, `HeapTag`, `Pair`, `ThreadHandle` and `ExternalObject` |
| [build.rs](build.rs) | One constructor per heap type, each naming the heap and the region |
| [template.rs](template.rs) | `ConstTemplate`: a heap literal, built fresh into its literal's region on each run |
| [arena.rs](arena.rs) | The allocation funnel over `FiberHeap`, region reference counts, and the funnels that write a store |
| [store.rs](store.rs) | The mutable stores, read through a guard |
| [region_slice.rs](region_slice.rs) | `RegionSlice`: a view of data a region owns |
| [fiberheap/](fiberheap/overview.md) | The per-VM heap: the physical region allocator |
| [closure.rs](closure.rs) | `Closure`, `TemplateRef`, and the code object's payload, header and unit |
| [code.rs](code.rs) | `Code`: the execution context a template yields |
| [capturemask.rs](capturemask.rs) | `CaptureMask`: which slots need a capture cell |
| [fiber.rs](fiber.rs) | `Fiber`, `FiberHandle`, `SuspendedFrame` and `FiberStatus`, and the `SIG_*` re-exports |
| [send/](send/mod.rs) | `SendValue`, `SendBundle` and `SendKey`, which nothing outside their tests calls; [the plan](../../docs/impl/send/plan.md) deletes them |
| [types.rs](types.rs) | `Arity`, `Mutability`, `SymbolId`, `NativeFn` and `TableKey` |
| [keyword.rs](keyword.rs) | Keyword identity and the static keyword vocabulary |
| [display.rs](display.rs) | `Display` and `Debug` for values |
| [error.rs](error.rs) | The constructors of an error value |
| [cycle.rs](cycle.rs) | Cycle detection for a recursive walk |
| [parameter.rs](parameter.rs) | The process's one dynamic-parameter id counter |
| [ffi.rs](ffi.rs) | `LibHandle` |
| [allocator.rs](allocator.rs) | `ElleAllocator` and `AllocatorBox`, behind `with-allocator` |
