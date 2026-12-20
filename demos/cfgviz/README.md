# Control flow graph demo

<!-- audited: 2026-12-20 -->

Renders the control flow graph of five Elle functions to DOT files, which Graphviz turns into SVG.

[cfgviz.lisp](cfgviz.lisp) defines the five functions and calls `fn/cfg` on
each with `:dot`. `fn/cfg` reads the closure's own LIR as `compile/lir` answers
it in [the data form](../../docs/spec/form.md), and writes one record per basic
block.

| Function | Shows |
|----------|-------|
| `identity` | one block that returns |
| `factorial` | a branch and a self-call |
| `fizzbuzz` | nested `cond` branches |
| `make-adder` | the closure it makes; the graph is `make-adder`'s own function |
| `eval-expr` | `match` dispatch, recursion and calls to `error` |

## Reading a graph

Each record holds the block's label, then its instructions, then its
terminator. An instruction reads as its kind, then `key=value` for each field,
then `@line:col` where it has a source position. A block's color names its
terminator: blue returns, orange branches, green emits, and grey does anything
else.

## Running it

Build Elle with `cargo build --release` first. Graphviz supplies `dot`.

```sh
make -C demos/cfgviz dots    # write the DOT files
make -C demos/cfgviz         # write the DOT files, then an SVG from each
make -C demos/cfgviz clean   # remove both
```
