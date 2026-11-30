# elle-plugin

<!-- audited: 2026-11-30 -->

The crate a plugin builds against instead of `elle`: the types that cross the boundary, the API table, and the entry-point macro.

The crate has no dependencies. [Plugins](../docs/plugins.md) holds why a
plugin resolves the API by name and when `ABI_VERSION` moves, and
[the plugin recipe](../docs/cookbook/plugins.md) walks through a plugin that
uses this crate.

## Types

| Type | Purpose |
|------|---------|
| `ElleValue` | Opaque 16-byte value, the same layout as elle's `Value` |
| `ElleResult` | A primitive's return: `{ signal: u32, value: ElleValue }` |
| `ElleCtx` | Opaque per-call capability; a primitive passes it into each allocating or naming call |
| `ElleApiLoader` | The host's version and resolve function, the whole ABI contract |
| `Api` | The resolved function pointers, built once at init by `elle_api!` |
| `EllePrimDef` | A primitive's name, function, signal, arity and documentation |
| `EllePrimFn` | `extern "C" fn(ctx, args, nargs) -> ElleResult` |
| `EllePluginCtx` | The registration context `elle_plugin_init` receives |
| `ElleKV` | A key-value pair for building a struct |

`SIG_OK`, `SIG_ERROR`, `SIG_IO` and the other signal constants mirror the
host's bits.

## Macros

| Macro | Purpose |
|-------|---------|
| `elle_api!` | Declares every API function, and generates `Api`, `Api::load()` and `ABI_FUNCTIONS` |
| `define_plugin!` | Generates the `elle_plugin_init` entry point and the `api()` accessor |

`elle_plugin_init` returns `-2` when the host's version differs from
`ABI_VERSION`, before it resolves a name, and `-1` when a name does not
resolve.

## Invariants

1. Every type that crosses the boundary is `#[repr(C)]`. `Api` stays inside
   the plugin, and is not.
2. A plugin never inspects an `ElleValue` or an `ElleCtx`; it reads and
   builds values through `Api`.
3. The host never unloads a plugin, so the string pointers an `EllePrimDef`
   holds into the plugin's static data stay valid.
4. `ABI_VERSION` is written once, in [lib.rs](src/lib.rs). The host reads it
   rather than copying it.
5. [tests.rs](src/tests.rs) pins the signature of every function the current
   version names, so a changed argument list cannot ship under the old number.
