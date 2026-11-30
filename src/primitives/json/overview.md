# json

<!-- audited: 2026-11-30 -->

The JSON primitives' parser and serializer, both hand-written, and the rules each keeps about regions, immutability and keywords.

[JSON](../../../docs/json.md) holds what the three primitives answer and the
errors they raise. This file holds how the module builds those answers.

| File | Role |
|------|------|
| [mod.rs](mod.rs) | The three primitives, their options and their declarations |
| [parser.rs](parser.rs) | `JsonParser`, a recursive descent over the text's characters |
| [serializer.rs](serializer.rs) | `serialize_value` and `serialize_value_pretty`, and the string escape both share |
| [tests.rs](tests.rs) | The refusal of a keyword no instance can spell |

## Invariants

1. The module uses no JSON library.
2. `JsonParser` holds the call's `NativeCtx`, so every value it builds is born
   in the call's region. It builds immutable arrays and immutable structs
   alone, never a list or a mutable collection.
3. Under `:keys :keyword`, the parser learns each key's spelling through
   `ctx.keyword` before it builds the key, so the struct's keys print.
4. A keyword writes as its spelling, from the calling instance's memo or the
   static vocabulary ([symbols](../../../docs/impl/symbol.md)). With neither,
   the serializer refuses it and names the hash; it has no fallback, because a
   written hash would read back as another name. The refusal points at a mint
   site elsewhere that never recorded a spelling, and
   [keyword-spelling.lisp](../../../tests/lang/keyword-spelling.lisp) pins the
   round trip for the runtime's own keys.
5. `serialize_value` and `serialize_value_pretty` are two walks over the same
   types. A type one of them accepts, the other accepts too, and a change to
   one is a change to both.
6. All three primitives declare `Signal::errors()` and `RegionEffect::Fresh`.
   Inference copies the declaration into each caller, so `try` reaches a
   failure at any depth, and [prim-json.lisp](../../../tests/lang/prim-json.lisp)
   pins it.
