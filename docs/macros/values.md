# Macros: the macro value

<!-- audited: 2026-12-01 -->

A macro is a heap value of type `:macro`: its name, parameter list, template, and a transformer slot its first expansion fills.

[overview.md](overview.md) defines the terms this document uses, and
[binding.md](binding.md) states what a program does with a macro value. This
document states the representation, which the macro values part of
[plan.md](plan.md) builds. That part changes a representation and no behavior.
No name evaluates to a macro until the one-walker part lands, so no program
holds one before then.

## What the value holds

A macro is `HeapObject::Macro`, under `HeapTag::Macro` and the value tag
`TAG_MACRO` ([values.md](../impl/values.md)).

| Field | Holds |
|-------|-------|
| `name` | The symbol the `defmacro` form names |
| `params` | The parameter list as written, a syntax object |
| `template` | The body, a syntax object |
| `transformer` | The compiled `(fn params template)` closure, or nil until the first expansion fills it |
| `traits` | Nil, as on every variant a program can see |

The five fields are five values, the size of the syntax variant, so a macro
makes no heap object larger. Two syntax nodes held inline would take 128 bytes
and set the size of every heap object.

`type-of` answers `:macro`. A macro equals only itself, and it orders and
hashes by identity, as a closure does. It displays as `#<macro when>`, because
`defmacro` records the name's spelling in the symbol table its expansion uses.
A compile context boots against the table of the instance it serves. So a
prelude macro displays by name after a source boot, as after an image boot,
which replays the image's name table. The JSON writer refuses a macro.

## Where a macro lives

`defmacro` mints a region for each macro and builds the macro there. It copies
the parameter list and the template into that region as syntax objects
([syntax.md](../impl/syntax.md)). The region is an ordinary counted region, and
nothing else lives in it. So a macro lives while something holds it, and a
dropped macro frees with its region.

`MacroDef` is the Rust handle on a macro. A clone takes a reference to the
macro's region, and a drop gives one back, as a `CodeUnit` does for a code
region ([template.md](../impl/region/template.md)). The heap records each
handle's reference as a Rust hold, because no edge table can see a holder in
Rust ([macroscope.md](../impl/region/macroscope.md)).

| Holder | Lets the macro go |
|--------|-------------------|
| The expander's table | When a `defmacro` of the same name replaces it, or the expander drops |
| An expansion of the macro | When the expansion returns |
| The REPL layer | When a later line defines the name again |

So a macro a unit defines frees when the unit's expander drops. A redefined
macro frees when the last expansion that looked it up returns.

A macro that a boot image carries lives in the hydrated region, which is a
process root ([boot.md](../impl/image/boot.md)). A handle on it counts a
reference to that region, and the macro lives until teardown.

## The transformer slot

The first expansion compiles `(fn params template)` in a unit of its own and
writes the closure into the slot ([the expander](../../src/syntax/expand/overview.md)).
No later expansion writes the slot. Every later expansion, in any unit, calls
the closure the slot holds. The fill is lazy because the transformer that a real expansion
context compiles is the one every later compile reuses
([sealing.md](../impl/image/sealing.md)).

- The closure lives on the macro's heap. The slot holds a value and names no
  heap, and nothing finds a value's heap from the value, so a compile context
  expands only on a VM that shares its heap ([pipeline.md](../pipeline.md)).
- The fill stores the closure through the mutable-store seam, so the slot holds
  a counted edge from the macro's region to the closure's
  ([ownership.md](../impl/region/ownership.md)). The compile's own reference
  goes back once the slot holds the closure. When the macro's region frees, its
  cascade releases the transformer.
- The macro-scope reclaim reads that edge in the closure region's incoming
  table. So a transformer compiled inside another expansion survives that
  expansion's close ([macroscope.md](../impl/region/macroscope.md)).
- Teardown drops every handle the instance holds before the sweep: the master
  expander's, the REPL layer's, and the `eval` expanders'. The closure's region
  holds the root region through the default trait tables, so a handle left past
  the sweep leaves the macro, its transformer and the root region as residue.
- Teardown empties the slot of each macro in the master expander's table before
  it drops the handles. A macro the image carries lives in the hydrated region,
  and a transformer filled after the boot calls code that lives there too. So
  the slot's edge and the transformer's reference form a cycle that no count
  frees. The master table holds every macro the image carries, so the emptying
  breaks each such cycle.
- A `defmacro` of the same name that runs while a transformer compiles builds a
  new macro with an empty slot. The compile fills the slot of the macro its
  expansion looked up.

The slot is the one field written after the macro is built, by the first
expansion and by the teardown that empties it. No program reads it, so the
macro is sealed for every reader except the expander.

## The macro table

The expander maps a name, as a `SymbolId`, to a handle on a macro. A clone of
the expander copies the map and takes a reference to each macro, so a fill
through one clone serves every clone. The REPL layer keeps handles on the
macros a line defined, and tells a redefinition from the instance's own macro
by identity. The one-walker part
replaces the table with bindings ([binding.md](binding.md)).

## In an image

A macro is sealed body data. The dumper copies its name through the name
table, its syntax objects and its closure through the value walk, and an empty
slot as nil ([sealing.md](../impl/image/sealing.md)). The layout probe measures
the variant, so the image fingerprint changes once, when the variant lands.
The boot root holds the macros as an array in name order
([boot.md](../impl/image/boot.md)). A filled slot whose closure lives in the
hydrated region counts no reference, because a region does not hold itself.

## Rejected alternatives

**Every macro in the root region.** No macro would free before teardown, so
each redefinition and each compile of a unit-local `defmacro` would strand a
macro and its transformer.

**A table from macro to transformer.** The macro would be immutable from
birth, but the instance would keep a second structure keyed by address, and
the boot image would carry it beside the macros.

**A transformer compiled by `defmacro`.** The transformer would see the macros
and `begin-for-syntax` definitions made before the `defmacro` form, not those
made before the first expansion. That changes behavior, and a boot would
compile every prelude macro whether or not a unit expands it.

**A struct for each macro.** The boot image carries one today. Nothing tells a
struct that holds a macro from data, and the identity of a definition needs an
`Rc` beside the struct.
