# string/format

<!-- audited: 2026-12-24 -->

How the `string/format` primitive divides its work: parse the template, check the arguments, render each value, splice the output.

[Formatting](../../../docs/format.md) holds what the primitive answers and the
errors it raises, as examples that run. This file holds which file does what.

| File | Role |
|------|------|
| [format.rs](../format.rs) | The entry point: it reads the template, parses it, and picks the mode from the placeholders' names |
| [parse.rs](parse.rs) | `parse_placeholders`: each placeholder's name, spec and byte span. It skips a doubled brace |
| [dispatch.rs](dispatch.rs) | `format_positional` and `format_named`: the arguments checked against the placeholders, then each value rendered |
| [value.rs](value.rs) | `format_value`: one value rendered under its spec, then padded to its width, after a number's sign where the spec's `0` asks |
| [build.rs](build.rs) | `build_output`: the rendered values spliced between the literal segments |
| [formatspec.rs](../formatspec.rs) | `parse_format_spec`: fill, align, width, precision, type, and the `0` before the width |

## Invariants

1. A placeholder's name decides the mode. An empty name is positional, and
   the entry point refuses a template that holds both kinds.
2. `unescape` turns `{{` and `}}` into one brace in a literal segment
   alone. A placeholder's text reaches the spec parser as written.
3. `format_value` resolves the default alignment from the value's type before
   `apply_width_align` pads, so the padding never meets `Align::Default`.
4. A value that is neither a number nor a string renders through
   `prim_to_string`, the primitive behind `string`, so the two agree.
5. Each literal segment, rendered value and run of fill is one piece of an
   `Apart` ([seam.rs](../string/seam.rs)), which keeps their graphemes apart.
