# Errors

<!-- audited: 2026-12-01 -->

The crate's one Rust error type, `LError`, the source locations it carries, and
the map from bytecode offset to location.

An Elle program raises an error as a value, a struct such as
`{:error :type-error :message "…"}`, and [errors](../../docs/errors.md) owns
those. This module holds the errors the Rust implementation returns.

## The types

| Type | What it is |
|------|------------|
| `LError` | `kind` and `location` |
| `ErrorKind` | Every category of error, each variant with the fields its message needs |
| `LResult<T>` | `Result<T, LError>` |
| `SourceLoc` | A file, line and column, re-exported from the reader |
| `LocationMap` | Bytecode instruction index to `SourceLoc`, which the emitter builds and the VM reads |
| `StackFrame` | A function name and location, which the VM builds for a runtime error's message |

A function that can fail returns `LResult`. A caller handles the error or
propagates it with `?`, and never drops it.

Every stage of a compile returns `LResult`: the reader, the expander, the
analyzer, the lowerer, and each pipeline entry point
([the pipeline](../pipeline/overview.md)). An error leaves the compile with
its kind and its location, and no stage writes a location into a message.

## Building an error

Build an `LError` through the constructor for its kind, in
[builders.rs](types/builders.rs), rather than through `LError::new`. Add a
location as the error passes a point that knows one:

```rust
LError::type_mismatch("integer", value.type_name())
LError::arity_mismatch(2, args.len())
LError::undefined_variable(&name).with_location(loc)
```

A compile stage builds its error from the span at fault, through the `Span`
constructors in [span.rs](../syntax/span.rs): `span.compile_err(msg)` for a
`CompileError`, and one more for each kind a compile raises.

`LError::generic`, and the conversions from `String` and `&str`, give the
`Generic` kind. Use it only where no kind fits. When a new failure deserves a
name of its own, add a variant to [kind.rs](types/kind.rs), its constructor,
and its line in `message`. Keep an error typed until it is shown:
`err.to_string()` too early loses the kind and the location.

## Showing an error

[display.rs](types/display.rs) renders an error three ways:

| Method | Output |
|--------|--------|
| `message()` | What is wrong, with no label and no location |
| `description()` | The message, behind the kind's label where the kind has one, such as `Compile error: ` |
| `format_with_source()` | The location, the source line with a caret under the column, then the description |

`Display` writes the location and the description, and reads no file.
`format_with_source` reads the file the location names, through
[formatting.rs](formatting.rs), and skips the source line when the file is
unknown or unreadable.

## An error a program catches

`Alloc::error_from(kind, &err)` builds the value an Elle program catches from
an `LError`, in the one region of the allocator
([rich errors](../../docs/impl/region/errors.md)):

| Field | Holds |
|-------|-------|
| `:error` | `kind`: `:compile-error`, or `:read-error` for the `read` primitive |
| `:message` | `message()` |
| `:code` | The lint code of the error's kind, from `LintCode::for_error_kind` |
| `:file`, `:line`, `:col` | The location, when the error has a known one |

`eval`, the module loaders and the `compile/` primitives raise a failed
compile this way.
