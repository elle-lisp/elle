# Errors

<!-- audited: 2026-11-29 -->

The crate's one Rust error type, `LError`, the source locations it carries, and
the map from bytecode offset to location.

An Elle program raises an error as a value, a struct such as
`{:error :type-error :message "…"}`, and [errors](../../docs/errors.md) owns
those. This module holds the errors the Rust implementation returns.

## The types

| Type | What it is |
|------|------------|
| `LError` | `kind`, `location` and `trace` |
| `ErrorKind` | Every category of error, each variant with the fields its message needs |
| `LResult<T>` | `Result<T, LError>` |
| `SourceLoc` | A file, line and column, re-exported from the reader |
| `LocationMap` | Bytecode instruction index to `SourceLoc`, which the emitter builds and the VM reads |
| `StackFrame` | A function name and location, which the VM builds for a runtime error's message |
| `TraceSource` | `None`, `Vm(frames)` or `Cps(frames)`; no caller sets one yet (#1601) |

A function that can fail returns `LResult`. A caller handles the error or
propagates it with `?`, and never drops it.

## Building an error

Build an `LError` through the constructor for its kind, in
[builders.rs](types/builders.rs), rather than through `LError::new`. Add a
location as the error passes a point that knows one:

```rust
LError::type_mismatch("integer", value.type_name())
LError::arity_mismatch(2, args.len())
LError::undefined_variable(&name).with_location(loc)
```

`LError::generic`, and the conversions from `String` and `&str`, give the
`Generic` kind. Use it only where no kind fits. When a new failure deserves a
name of its own, add a variant to [kind.rs](types/kind.rs), its constructor,
and its line in `description`. Keep an error typed until it is shown:
`err.to_string()` too early loses the kind and the location.

## Showing an error

[display.rs](types/display.rs) renders an error three ways:

| Method | Output |
|--------|--------|
| `description()` | The kind's message alone |
| `located()` | `file:line:col: ` in front of the description, when the error has a location |
| `format_with_source()` | The location, the source line with a caret under the column, then the description |

`Display` writes the location and the description, and reads no file.
`format_with_source` reads the file the location names, through
[formatting.rs](formatting.rs), and skips the source line when the file is
unknown or unreadable. `parse_located_error` in [mod.rs](mod.rs) splits a
`file:line:col: message` string back into its parts.
