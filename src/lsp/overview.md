# Language server

<!-- audited: 2026-11-29 -->

`elle lsp` serves editors over the Language Server Protocol: diagnostics,
navigation, rename, completion and formatting.

The server is synchronous. [run.rs](run.rs) reads each `Content-Length` framed
JSON-RPC message from stdin, answers on stdout, and runs no async runtime. It
replies to each request and to no notification. A request for a method it lacks
answers error -32601, JSON-RPC's MethodNotFound. After `exit` it returns 0 when a
`shutdown` came first, and 1 otherwise. [tests/cli/lsp.lisp](../../tests/cli/lsp.lisp)
drives the binary through that lifecycle.

## A document's compile

[state.rs](state.rs) holds each open document: its text, its diagnostics and
its symbol index. A client sends the whole text on every change, and each open,
change and save compiles the document again from it:

| Step | What it does |
|------|--------------|
| `analyze_file` | Reads, expands and analyzes the text as one letrec, and runs none of it |
| `extract_symbols_from_hir` | Builds the document's index ([symbols](../symbols/README.md)) |
| `snap_definition_locations` | Moves each definition's column onto its name |
| the diagnostics | Each analysis error, then `lint_analysis`'s findings, with the codes `elle lint` reports |

An analysis that fails outright, on a form the reader cannot close for example,
leaves one `syntax-error` diagnostic at the location its message names.

The analysis is given the document's path, read off its `file://` URI, as the
source name. So every location in the index names the real file, and a location
turned back into a URI matches the one the client sent.

The analyzer records a definition at its initializer: for `(def foo 1)`, at the
`1`. Usages already point at the name. Rename and definition must land on
`foo`, so [locate.rs](locate.rs) moves each definition's column to the nearest
whole-word match of its name on that line. The `compile/*` API does not snap.

Every document compiles against one resident instance, which boots as `elle`
does and lives as long as the server. An analysis runs no code, so a document's
`def` never becomes a global another document can see. A macro one document
defines expands only in that document, and only while its source defines it.

## The providers

Hover, definition, references and rename first ask which symbol is under the
cursor. `locate::symbol_at` answers for all four: it tests each definition and
each usage against the length of its name, and the nearest start wins.
[locate.rs](locate.rs) also builds the `file://` URIs and the ranges every
provider returns.

| Request | Answered by |
|---------|-------------|
| `textDocument/hover` | [hover.rs](hover.rs): the symbol's name, kind, arity and documentation |
| `textDocument/completion` | [completion.rs](completion.rs): the document's definitions and the global functions that start with the prefix, sorted by label; a definition hides a global of its name |
| `textDocument/definition` | [definition.rs](definition.rs) |
| `textDocument/references` | [references.rs](references.rs) |
| `textDocument/rename` | [rename.rs](rename.rs): edits within the requested document alone |
| `textDocument/documentSymbol`, `workspace/symbol` | [documentsymbol.rs](documentsymbol.rs): one document's index, or every open one's |
| `textDocument/formatting` | [formatting.rs](formatting.rs): `format_code` over the text, which needs no analysis |

Completion's builtin names are the global functions of the compile context,
less the `%` intrinsics and the `__` gensyms. Their documentation, and hover's,
comes from the VM's docs map. Each item carries its documentation, so the
server advertises no `completionItem/resolve`.

`workspace/didChangeWatchedFiles` compiles again each changed file that is
open, and ignores the rest. No index spans the workspace, so rename cannot
reach another file, and a closed file has nothing to refresh.
